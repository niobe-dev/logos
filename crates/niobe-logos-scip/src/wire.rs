// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The protocol buffer wire format, as much of it as a SCIP index uses:
//! read with every length held to the bytes left, and written back.
//!
//! A SCIP file comes from a program that ran the repository's own build, so
//! it is read as hostile: a length longer than what follows, a number of
//! more than ten bytes or past 64 bits, or a group, which SCIP never
//! writes, refuses the whole file, saying where.

use crate::ScipError;

/// One field's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Value<'a> {
    /// A number.
    Varint(u64),
    /// Bytes: a text, a message or numbers packed together.
    Bytes(&'a [u8]),
    /// A fixed-width number, which SCIP does not use and is passed over.
    Fixed,
}

/// The fields of one message, read in turn.
pub(crate) struct Fields<'a> {
    bytes: &'a [u8],
    at: usize,
    base: usize,
}

impl<'a> Fields<'a> {
    /// The fields of `bytes`, which start `base` bytes into the file, so
    /// that a refusal says where in the file it is.
    pub(crate) const fn new(bytes: &'a [u8], base: usize) -> Self {
        Self { bytes, at: 0, base }
    }

    /// Where the next field starts in the file.
    pub(crate) const fn offset(&self) -> usize {
        self.base + self.at
    }

    /// The next field's number, where it starts in the file and its value,
    /// or `None` past the last.
    pub(crate) fn next(&mut self) -> Result<Option<(u64, usize, Value<'a>)>, ScipError> {
        if self.at == self.bytes.len() {
            return Ok(None);
        }
        let key = self.varint()?;
        let field = key >> 3;
        let value = match key & 7 {
            0 => Value::Varint(self.varint()?),
            1 => {
                self.skip(8)?;
                Value::Fixed
            }
            2 => {
                let length = self.varint()?;
                let length = usize::try_from(length).map_err(|_| self.refused("a length"))?;
                let start = self.at;
                self.skip(length)?;
                Value::Bytes(&self.bytes[start..self.at])
            }
            5 => {
                self.skip(4)?;
                Value::Fixed
            }
            _ => return Err(self.refused("a group or a wire type SCIP does not write")),
        };
        Ok(Some((field, self.base + self.at, value)))
    }

    fn varint(&mut self) -> Result<u64, ScipError> {
        let mut value = 0_u64;
        for shift in (0..64).step_by(7) {
            let Some(&byte) = self.bytes.get(self.at) else {
                return Err(self.refused("a number cut short"));
            };
            self.at += 1;
            // The tenth byte holds the 64th bit alone: any more is a number
            // a `u64` cannot hold, which the shift would drop unsaid.
            if shift == 63 && byte & 0x7f > 1 {
                return Err(self.refused("a number past 64 bits"));
            }
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(self.refused("a number of more than ten bytes"))
    }

    fn skip(&mut self, length: usize) -> Result<(), ScipError> {
        match self.bytes.len() - self.at >= length {
            true => {
                self.at += length;
                Ok(())
            }
            false => Err(self.refused("a length past the end")),
        }
    }

    const fn refused(&self, what: &'static str) -> ScipError {
        ScipError::Malformed {
            at: self.base + self.at,
            what,
        }
    }
}

/// The numbers packed in `bytes`, at most `most` of them; `None` where they
/// are cut short or there are more.
pub(crate) fn packed(bytes: &[u8], most: usize) -> Option<Vec<u64>> {
    let mut fields = Fields::new(bytes, 0);
    let mut numbers = Vec::new();
    while fields.at < bytes.len() {
        if numbers.len() == most {
            return None;
        }
        numbers.push(fields.varint().ok()?);
    }
    Some(numbers)
}

/// A message being written.
#[derive(Debug, Default)]
pub(crate) struct Writer {
    pub(crate) bytes: Vec<u8>,
}

impl Writer {
    pub(crate) fn varint(&mut self, field: u64, value: u64) {
        self.number(field << 3);
        self.number(value);
    }

    pub(crate) fn bytes(&mut self, field: u64, bytes: &[u8]) {
        self.number((field << 3) | 2);
        self.number(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
        self.bytes.extend_from_slice(bytes);
    }

    pub(crate) fn packed(&mut self, field: u64, numbers: &[u64]) {
        let mut inner = Self::default();
        numbers.iter().for_each(|&number| inner.number(number));
        self.bytes(field, &inner.bytes);
    }

    fn number(&mut self, mut value: u64) {
        loop {
            let low = u8::try_from(value & 0x7f).unwrap_or(0);
            value >>= 7;
            match value {
                0 => {
                    self.bytes.push(low);
                    return;
                }
                _ => self.bytes.push(low | 0x80),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Fields, Value, Writer, packed};
    use crate::ScipError;

    #[test]
    fn a_number_reads_back_whatever_its_size() {
        for value in [0, 1, 127, 128, 300, u64::from(u32::MAX), u64::MAX] {
            let mut written = Writer::default();
            written.varint(3, value);
            let mut fields = Fields::new(&written.bytes, 0);
            let (field, _, read) = fields.next().expect("whole").expect("one field");
            assert_eq!((field, read), (3, Value::Varint(value)));
            assert_eq!(fields.next(), Ok(None));
        }
    }

    #[test]
    fn a_length_past_the_end_is_refused_where_it_is() {
        let mut fields = Fields::new(&[0x0a, 0x05, b'a'], 100);
        assert_eq!(
            fields.next(),
            Err(ScipError::Malformed {
                at: 102,
                what: "a length past the end"
            })
        );
    }

    #[test]
    fn a_number_of_eleven_bytes_and_a_group_are_refused() {
        let long = [
            0x08, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01,
        ];
        assert!(Fields::new(&long, 0).next().is_err());
        assert!(Fields::new(&[0x0b], 0).next().is_err());
    }

    #[test]
    fn a_tenth_byte_past_sixty_four_bits_is_refused_where_it_is_and_the_widest_reads() {
        let widest = [
            0x08, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01,
        ];
        let (_, _, read) = Fields::new(&widest, 0)
            .next()
            .expect("whole")
            .expect("a field");
        assert_eq!(read, Value::Varint(u64::MAX));
        for tenth in [0x02, 0x7f] {
            let mut past = widest;
            past[10] = tenth;
            assert_eq!(
                Fields::new(&past, 100).next(),
                Err(ScipError::Malformed {
                    at: 111,
                    what: "a number past 64 bits"
                }),
                "a tenth byte of {tenth:#x}"
            );
            assert_eq!(packed(&past[1..], 4), None, "nor read packed");
        }
    }

    #[test]
    fn packed_numbers_read_back_and_too_many_are_refused() {
        let mut written = Writer::default();
        written.packed(1, &[7, 300, 2]);
        let mut fields = Fields::new(&written.bytes, 0);
        let Some((1, _, Value::Bytes(inner))) = fields.next().expect("whole") else {
            panic!("a packed field");
        };
        assert_eq!(packed(inner, 4), Some(vec![7, 300, 2]));
        assert_eq!(packed(inner, 2), None);
        assert_eq!(packed(&[0x80], 4), None);
    }
}
