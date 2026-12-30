// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `.logos/structure.toml`: what a repository is made of, as someone wrote
//! it — each component by its name, what it is for and the paths it holds,
//! at the top or inside another. It is a claim about the code and never a
//! fact read off it: [`super::Structure`] draws from it and says where the
//! code no longer holds what it names.

use std::fmt;

use niobe_logos_core::RepoPath;
use toml::de::{DeTable, DeValue};

/// Where the file is, from the repository's root.
pub const PATH: &str = ".logos/structure.toml";

/// The largest file read.
pub const LARGEST: u64 = 256 * 1024;

/// The most components one file names.
const MOST: usize = 400;

/// The most characters of a component's name.
const NAME_MOST: usize = 40;

/// The most characters of what a component is for.
const PURPOSE_MOST: usize = 160;

/// The most paths one component holds.
const HOLDS_MOST: usize = 200;

/// The components a file names, in the order it names them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Written {
    components: Vec<WrittenComponent>,
}

/// One component as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenComponent {
    /// What it is called.
    pub name: String,
    /// What it is for, where that is written.
    pub purpose: Option<String>,
    /// The component it is inside of; `None` at the top.
    pub within: Option<String>,
    /// The folders and files it holds.
    pub holds: Vec<RepoPath>,
}

impl Written {
    /// The components `text` names, or why it names none.
    pub fn parse(text: &str) -> Result<Self, WrittenError> {
        let table = DeTable::parse(text).map_err(|why| WrittenError {
            at: None,
            why: why.message().to_owned(),
        })?;
        let mut components: Vec<WrittenComponent> = Vec::new();
        for (key, value) in table.get_ref() {
            let key: &str = key.get_ref();
            if key != "component" {
                return Err(WrittenError {
                    at: None,
                    why: format!("`{key}` is no key of it, which holds only [[component]]"),
                });
            }
            let DeValue::Array(listed) = value.get_ref() else {
                return Err(WrittenError {
                    at: None,
                    why: "each component is written as [[component]]".to_owned(),
                });
            };
            if listed.len() > MOST {
                return Err(WrittenError {
                    at: None,
                    why: format!("it names more than {MOST} components"),
                });
            }
            for (at, one) in listed.iter().enumerate() {
                let refused = |why: String| WrittenError {
                    at: Some(at.saturating_add(1)),
                    why,
                };
                let DeValue::Table(one) = one.get_ref() else {
                    return Err(refused("it is no table".to_owned()));
                };
                components.push(component(one).map_err(refused)?);
            }
        }
        let written = Self { components };
        written.checked()
    }

    /// The components written inside `within`, at the top where `None`.
    pub fn inside<'a>(
        &'a self,
        within: Option<&'a str>,
    ) -> impl Iterator<Item = &'a WrittenComponent> {
        self.components
            .iter()
            .filter(move |one| one.within.as_deref() == within)
    }

    /// Every component, in the order written.
    pub fn components(&self) -> &[WrittenComponent] {
        &self.components
    }

    /// Itself, where every name is one component's alone and none is inside
    /// itself.
    fn checked(self) -> Result<Self, WrittenError> {
        for (at, one) in self.components.iter().enumerate() {
            let refused = |why: String| WrittenError {
                at: Some(at.saturating_add(1)),
                why,
            };
            let before = self.components.get(..at).unwrap_or_default();
            if before.iter().any(|earlier| earlier.name == one.name) {
                return Err(refused(format!("`{}` is named twice", one.name)));
            }
            if one.name == super::EVERYTHING_ELSE {
                return Err(refused(format!(
                    "`{}` is what the code no component holds is called",
                    one.name
                )));
            }
            let mut above = one.within.as_deref();
            for _ in 0..=self.components.len() {
                let Some(name) = above else { break };
                // One named by a package's manifest ends at the top as well.
                let Some(found) = self.components.iter().find(|other| other.name == name) else {
                    above = None;
                    break;
                };
                above = found.within.as_deref();
            }
            if above.is_some() {
                return Err(refused(format!("`{}` is within itself", one.name)));
            }
        }
        Ok(self)
    }
}

fn component(table: &DeTable<'_>) -> Result<WrittenComponent, String> {
    let (mut name, mut purpose, mut within, mut holds) = (None, None, None, Vec::new());
    for (key, value) in table {
        let key: &str = key.get_ref();
        let value = value.get_ref();
        match key {
            "name" => name = Some(line(key, value, NAME_MOST)?),
            "purpose" => purpose = Some(line(key, value, PURPOSE_MOST)?),
            "within" => within = Some(line(key, value, NAME_MOST)?),
            "holds" => holds = paths(value)?,
            _ => return Err(format!("`{key}` is no key of a component")),
        }
    }
    let name = name.ok_or("it has no `name`")?;
    if holds.is_empty() {
        return Err(format!("`{name}` holds nothing: `holds` lists its paths"));
    }
    Ok(WrittenComponent {
        name,
        purpose,
        within,
        holds,
    })
}

/// A value that is one line of text of at most `most` characters.
fn line(key: &str, value: &DeValue<'_>, most: usize) -> Result<String, String> {
    let DeValue::String(text) = value else {
        return Err(format!("`{key}` is no text"));
    };
    let text = text.trim();
    if text.is_empty() {
        return Err(format!("`{key}` is empty"));
    }
    if text.chars().any(char::is_control) {
        return Err(format!("`{key}` is not one line of text"));
    }
    if text.chars().count() > most {
        return Err(format!("`{key}` is longer than {most} characters"));
    }
    Ok(text.to_owned())
}

fn paths(value: &DeValue<'_>) -> Result<Vec<RepoPath>, String> {
    let DeValue::Array(listed) = value else {
        return Err("`holds` is no list of paths".to_owned());
    };
    if listed.len() > HOLDS_MOST {
        return Err(format!("`holds` lists more than {HOLDS_MOST} paths"));
    }
    listed
        .iter()
        .map(|path| {
            let DeValue::String(path) = path.get_ref() else {
                return Err("`holds` lists something that is no path".to_owned());
            };
            RepoPath::new(path.trim_end_matches('/'))
                .map_err(|why| format!("`holds` lists `{path}`: {why}"))
        })
        .collect()
}

/// Why the file could not be read as components.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenError {
    /// Which component, counted from 1; `None` where it is the whole file.
    at: Option<usize>,
    why: String,
}

impl fmt::Display for WrittenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.at {
            Some(at) => write!(f, "component {at}: {}", self.why),
            None => f.write_str(&self.why),
        }
    }
}

impl std::error::Error for WrittenError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_component_is_read_with_what_it_is_for_and_what_it_holds() {
        let written = Written::parse(
            "[[component]]\nname = \"tui\"\npurpose = \"The screen.\"\nholds = [\"crates/tui/\"]\n\n[[component]]\nname = \"Editor\"\nwithin = \"tui\"\nholds = [\"crates/tui/src/editor.rs\", \"crates/tui/src/editor\"]\n",
        )
        .expect("two components");
        let top: Vec<&str> = written.inside(None).map(|one| one.name.as_str()).collect();
        assert_eq!(top, ["tui"]);
        let inside: Vec<usize> = written
            .inside(Some("tui"))
            .map(|one| one.holds.len())
            .collect();
        assert_eq!(inside, [2]);
        assert_eq!(
            written.components()[0].holds,
            [RepoPath::new("crates/tui").expect("a path")]
        );
    }

    #[test]
    fn a_file_that_says_something_else_is_refused_by_the_component_and_the_key() {
        for (text, said) in [
            (
                "name = \"tui\"\n",
                "`name` is no key of it, which holds only [[component]]",
            ),
            (
                "[[component]]\nholds = [\"a\"]\n",
                "component 1: it has no `name`",
            ),
            (
                "[[component]]\nname = \"a\"\n",
                "component 1: `a` holds nothing: `holds` lists its paths",
            ),
            (
                "[[component]]\nname = \"a\"\nholds = [\"a\"]\ncolour = \"red\"\n",
                "component 1: `colour` is no key of a component",
            ),
            (
                "[[component]]\nname = \"a\"\nholds = [\"a\"]\n[[component]]\nname = \"a\"\nholds = [\"b\"]\n",
                "component 2: `a` is named twice",
            ),
            (
                "[[component]]\nname = \"a\"\nwithin = \"b\"\nholds = [\"a\"]\n[[component]]\nname = \"b\"\nwithin = \"a\"\nholds = [\"b\"]\n",
                "component 1: `a` is within itself",
            ),
            (
                "[[component]]\nname = \"a\\u001bb\"\nholds = [\"a\"]\n",
                "component 1: `name` is not one line of text",
            ),
        ] {
            let refused = Written::parse(text).expect_err(text);
            assert_eq!(refused.to_string(), said);
        }
        assert!(
            Written::parse("[[component]]\nname = \"a\"\nholds = [\"../b\"]\n").is_err(),
            "a path climbing out of the repository"
        );
    }
}
