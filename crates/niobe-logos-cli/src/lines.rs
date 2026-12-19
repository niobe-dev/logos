// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! JSON-RPC 2.0 read a line at a time and answered a line at a time, as
//! `logos mcp` and `logos serve` speak it on standard input and output.
//!
//! A client is a program Logos did not write, so every line is hostile: a
//! line past [`MOST`] is passed over to its end without being held, one
//! that is not JSON or not a request is answered with an error, and a
//! request whose answer panics fails alone. Each of them is answered and
//! the next line read, so one bad request never ends the session the
//! client depends on.

use std::io::{self, BufRead, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};

use serde_json::{Map, Value, json};

/// The most bytes a request's line may hold, its line break left out.
pub const MOST: usize = 1 << 20;

/// The line was not JSON.
pub const PARSE_ERROR: i64 = -32_700;

/// The line was JSON but no request: no object, no `jsonrpc` of `2.0`, or
/// no method; or it was past [`MOST`].
pub const INVALID_REQUEST: i64 = -32_600;

/// No method of the name is answered.
pub const METHOD_NOT_FOUND: i64 = -32_601;

/// The method's parameters are not what it takes.
pub const INVALID_PARAMS: i64 = -32_602;

/// Answering failed inside Logos.
pub const INTERNAL_ERROR: i64 = -32_603;

/// What answering a request can fail with: a JSON-RPC error's code and
/// message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The error's code.
    pub code: i64,
    /// What went wrong, in words.
    pub message: String,
}

impl Refusal {
    /// A refusal of `code`, saying `message`.
    pub fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

/// One line as it was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// A line of text, its line break left out.
    Text(String),
    /// A line past [`MOST`], passed over to its end; how many bytes it
    /// held.
    TooLong(usize),
    /// A line that is not UTF-8.
    NotUtf8,
}

/// The next line of `reader`, or `None` at its end. A line longer than
/// `most` bytes is read to its end and dropped as it is read, so it never
/// takes more memory than a buffer.
pub fn next_line(reader: &mut impl BufRead, most: usize) -> io::Result<Option<Line>> {
    let mut held: Vec<u8> = Vec::new();
    let mut seen = 0_usize;
    let mut any = false;
    loop {
        let buffer = match reader.fill_buf() {
            Ok(buffer) => buffer,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        if buffer.is_empty() {
            break;
        }
        any = true;
        let (piece, ended) = match buffer.iter().position(|byte| *byte == b'\n') {
            Some(at) => (&buffer[..at], Some(at)),
            None => (buffer, None),
        };
        seen = seen.saturating_add(piece.len());
        if seen <= most {
            held.extend_from_slice(piece);
        }
        let used = ended.map_or(buffer.len(), |at| at.saturating_add(1));
        reader.consume(used);
        if ended.is_some() {
            break;
        }
    }
    if !any {
        return Ok(None);
    }
    if seen > most {
        return Ok(Some(Line::TooLong(seen)));
    }
    if held.last() == Some(&b'\r') {
        held.pop();
    }
    Ok(Some(match String::from_utf8(held) {
        Ok(text) => Line::Text(text),
        Err(_) => Line::NotUtf8,
    }))
}

/// Reads requests from `reader` until it ends, hands each to `answer` with
/// its method and parameters, and writes each reply to `writer` as a line.
/// A notification, a request with no `id`, is answered with nothing. A
/// failure to write ends the loop, since the client is gone.
pub fn serve(
    mut reader: impl BufRead,
    mut writer: impl Write,
    mut answer: impl FnMut(&str, Value) -> Result<Value, Refusal>,
) -> io::Result<()> {
    while let Some(line) = next_line(&mut reader, MOST)? {
        if let Some(reply) = reply_to(line, &mut answer) {
            let mut bytes = serde_json::to_vec(&reply).map_err(io::Error::other)?;
            bytes.push(b'\n');
            writer.write_all(&bytes)?;
            writer.flush()?;
        }
    }
    Ok(())
}

/// The reply to one line; none for a blank line or a notification.
fn reply_to(
    line: Line,
    answer: &mut impl FnMut(&str, Value) -> Result<Value, Refusal>,
) -> Option<Value> {
    let text = match line {
        Line::Text(text) => text,
        Line::TooLong(bytes) => {
            return Some(error(
                &Value::Null,
                &Refusal::new(
                    INVALID_REQUEST,
                    format!(
                        "the line holds {bytes} bytes, past the {MOST} a request may hold; it was not read"
                    ),
                ),
            ));
        }
        Line::NotUtf8 => {
            return Some(error(
                &Value::Null,
                &Refusal::new(PARSE_ERROR, "the line is not UTF-8"),
            ));
        }
    };
    if text.trim().is_empty() {
        return None;
    }
    let request: Value = match serde_json::from_str(&text) {
        Ok(request) => request,
        Err(why) => {
            return Some(error(
                &Value::Null,
                &Refusal::new(PARSE_ERROR, format!("the line is not JSON: {why}")),
            ));
        }
    };
    let Some(request) = request.as_object() else {
        return Some(error(
            &Value::Null,
            &Refusal::new(
                INVALID_REQUEST,
                "a request is one JSON object on a line of its own",
            ),
        ));
    };
    let id = request
        .get("id")
        .filter(|id| id.is_string() || id.is_number())
        .cloned();
    match read_request(request) {
        Ok((method, params)) => {
            let answered = catch_unwind(AssertUnwindSafe(|| answer(method, params)))
                .unwrap_or_else(|_| {
                    Err(Refusal::new(
                        INTERNAL_ERROR,
                        "answering this request failed inside logos; the next request is answered as before",
                    ))
                });
            let id = id?;
            Some(match answered {
                Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
                Err(refusal) => error(&id, &refusal),
            })
        }
        Err(refusal) => Some(error(&id.unwrap_or(Value::Null), &refusal)),
    }
}

/// The method and parameters of a request, which must say `jsonrpc` is
/// `2.0` and name its method; parameters left out are an empty object.
fn read_request(request: &Map<String, Value>) -> Result<(&str, Value), Refusal> {
    if request.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err(Refusal::new(
            INVALID_REQUEST,
            "a request says \"jsonrpc\": \"2.0\"",
        ));
    }
    if let Some(id) = request.get("id")
        && !(id.is_string() || id.is_number())
    {
        return Err(Refusal::new(
            INVALID_REQUEST,
            "a request's id is a string or a number",
        ));
    }
    let method = request
        .get("method")
        .and_then(Value::as_str)
        .ok_or_else(|| Refusal::new(INVALID_REQUEST, "a request names its method"))?;
    let params = request
        .get("params")
        .cloned()
        .unwrap_or_else(|| Value::Object(Map::new()));
    Ok((method, params))
}

fn error(id: &Value, refusal: &Refusal) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": refusal.code, "message": refusal.message },
    })
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        clippy::panic,
        reason = "tests: a failed expectation, or a handler made to panic, is the point"
    )]

    use super::*;

    /// What `serve` writes for `input`, line by line, each read as JSON.
    fn replies(input: &[u8]) -> Vec<Value> {
        let mut written = Vec::new();
        serve(input, &mut written, |method, params| match method {
            "echo" => Ok(params),
            "boom" => panic!("a handler that panics"),
            "refuse" => Err(Refusal::new(INVALID_PARAMS, "not these")),
            _ => Err(Refusal::new(METHOD_NOT_FOUND, "no such method")),
        })
        .expect("the loop ends with its input");
        String::from_utf8(written)
            .expect("replies are UTF-8")
            .lines()
            .map(|line| serde_json::from_str(line).expect("each reply is a line of JSON"))
            .collect()
    }

    #[test]
    fn a_request_is_answered_under_its_id_and_a_notification_with_nothing() {
        let got = replies(
            b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\",\"params\":{\"a\":1}}\n\
              {\"jsonrpc\":\"2.0\",\"method\":\"echo\"}\n\
              {\"jsonrpc\":\"2.0\",\"id\":\"x\",\"method\":\"refuse\"}\n",
        );
        assert_eq!(
            got,
            [
                json!({ "jsonrpc": "2.0", "id": 1, "result": { "a": 1 } }),
                json!({ "jsonrpc": "2.0", "id": "x", "error": { "code": INVALID_PARAMS, "message": "not these" } }),
            ]
        );
    }

    #[test]
    fn a_panic_fails_its_request_alone_and_the_next_is_answered() {
        let got = replies(
            b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"boom\"}\n\
              {\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"echo\",\"params\":[]}\n",
        );
        assert_eq!(got.len(), 2);
        assert_eq!(got[0]["id"], 1);
        assert_eq!(got[0]["error"]["code"], INTERNAL_ERROR);
        assert_eq!(got[1], json!({ "jsonrpc": "2.0", "id": 2, "result": [] }));
    }

    #[test]
    fn a_line_past_the_limit_is_refused_unheld_and_the_next_is_answered() {
        let mut input = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"echo\",\"params\":\"".to_vec();
        input.extend(std::iter::repeat_n(b'x', MOST));
        input.extend_from_slice(b"\"}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"echo\"}\n");
        let got = replies(&input);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0]["id"], Value::Null);
        assert_eq!(got[0]["error"]["code"], INVALID_REQUEST);
        let said = got[0]["error"]["message"].as_str().expect("a message");
        assert!(said.contains("past the 1048576"), "{said}");
        assert_eq!(got[1]["id"], 2);
        assert_eq!(got[1]["result"], json!({}));
    }

    #[test]
    fn a_line_of_exactly_the_limit_is_read() {
        let mut reader: &[u8] = &[b'a'; 8];
        assert_eq!(
            next_line(&mut reader, 8).expect("read"),
            Some(Line::Text("aaaaaaaa".to_owned()))
        );
        let mut reader: &[u8] = &[b'a'; 9];
        assert_eq!(
            next_line(&mut reader, 8).expect("read"),
            Some(Line::TooLong(9))
        );
        assert_eq!(next_line(&mut reader, 8).expect("read"), None);
    }

    #[test]
    fn what_is_no_request_is_refused_and_the_next_is_answered() {
        let got = replies(
            b"not json\n\
              \xff\xfe\n\
              [1,2]\n\
              {\"id\":3,\"method\":\"echo\"}\n\
              {\"jsonrpc\":\"2.0\",\"id\":{\"a\":1},\"method\":\"echo\"}\n\
              {\"jsonrpc\":\"2.0\",\"id\":4}\n\
              \n\
              {\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"echo\"}\r\n",
        );
        let codes: Vec<&Value> = got.iter().map(|reply| &reply["error"]["code"]).collect();
        assert_eq!(
            codes,
            [
                &json!(PARSE_ERROR),
                &json!(PARSE_ERROR),
                &json!(INVALID_REQUEST),
                &json!(INVALID_REQUEST),
                &json!(INVALID_REQUEST),
                &json!(INVALID_REQUEST),
                &Value::Null,
            ]
        );
        assert_eq!(got[3]["id"], 3, "an id is answered under where it is read");
        assert_eq!(got[6], json!({ "jsonrpc": "2.0", "id": 5, "result": {} }));
    }
}
