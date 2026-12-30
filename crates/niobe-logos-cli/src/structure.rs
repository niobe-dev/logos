// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! What a repository is made of, above its files and folders: its
//! components and the uses between them, a level at a time.
//!
//! A level is what someone wrote in `.logos/structure.toml` ([`written`]);
//! where nobody wrote one, the top is the packages the manifests name
//! ([`packages`]), and what is inside one is its modules, put into groups by
//! the uses between them where there are many ([`grouping`]). A component's
//! uses are those of the code it holds, so a level says what the code does
//! and only its names are anybody's claim. What no component of a written
//! level or of the packages holds is a component of its own,
//! [`EVERYTHING_ELSE`], so no use is left out unsaid.
//!
//! A test, a benchmark, an example and a fixture is no part of what a
//! component is made of: their files are counted ([`Level::tests`]) and
//! their uses left out, since what a test uses says nothing of the design.

pub mod grouping;
pub mod packages;
pub mod written;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

use niobe_logos_core::link::{Known, LinkKind, Use};
use niobe_logos_core::node::Tree;
use niobe_logos_core::{NodeId, NodeKind, RepoPath};

use packages::Package;
use written::Written;

/// The component holding what no other of its level does.
pub const EVERYTHING_ELSE: &str = "everything else";

/// The group of the modules that belong with no other.
const LONE: &str = "other modules";

/// The most modules a level shows one by one; more are put into groups.
const MODULES_MOST: usize = 12;

/// The most that no longer fits said one by one.
const UNFIT_MOST: usize = 20;

/// Folders whose files are tests, benchmarks, examples or fixtures.
const TEST_FOLDERS: &[&str] = &[
    "tests",
    "test",
    "__tests__",
    "spec",
    "specs",
    "benches",
    "benchmarks",
    "examples",
    "fixtures",
    "testdata",
    "e2e",
];

/// Folders that hold a package's code and say nothing of it.
const SOURCE_FOLDERS: &[&str] = &["src", "lib", "source", "sources"];

/// The code a structure is read off: each file, and the uses between them.
#[derive(Debug)]
pub struct Code {
    files: Vec<CodeFile>,
    uses: BTreeMap<(usize, usize), Counted>,
}

#[derive(Debug)]
struct CodeFile {
    path: RepoPath,
    /// How many parts it holds, which is what its size is told by.
    parts: usize,
    test: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Counted {
    uses: u64,
    exact: u64,
}

impl Code {
    /// The files `tree` holds and `uses` between them, each use counted
    /// once however the call it makes passes values.
    pub fn of(tree: &Tree, uses: &[Use]) -> Self {
        let mut files: Vec<CodeFile> = Vec::new();
        let mut file_of: HashMap<&NodeId, usize> = HashMap::new();
        let mut walk: Vec<(&NodeId, Option<usize>)> = vec![(tree.root().id(), None)];
        while let Some((id, within)) = walk.pop() {
            let within = match (id, tree.get(id).map(niobe_logos_core::Node::kind)) {
                (NodeId::Path(path), Some(NodeKind::File)) => {
                    files.push(CodeFile {
                        path: path.clone(),
                        parts: 0,
                        test: is_test(path),
                    });
                    files.len().checked_sub(1)
                }
                _ => within,
            };
            if let Some(file) = within {
                file_of.insert(id, file);
                if let Some(file) = files.get_mut(file) {
                    file.parts = file.parts.saturating_add(1);
                }
            }
            walk.extend(tree.children(id).map(|child| (child.id(), within)));
        }
        let mut counted: BTreeMap<(usize, usize), Counted> = BTreeMap::new();
        for one in uses.iter().filter(|one| one.kind != LinkKind::Passes) {
            let (Some(&from), Some(&to)) = (file_of.get(&one.from), file_of.get(&one.to)) else {
                continue;
            };
            if from == to {
                continue;
            }
            let held = counted.entry((from, to)).or_default();
            held.uses = held.uses.saturating_add(1);
            if matches!(one.known, Known::Exact) {
                held.exact = held.exact.saturating_add(1);
            }
        }
        Self {
            files,
            uses: counted,
        }
    }
}

/// Whether a file is a test, a benchmark, an example or a fixture, by the
/// folder it is in or by its name.
fn is_test(path: &RepoPath) -> bool {
    let mut folders: Vec<&str> = path.parts().collect();
    let name = folders.pop().unwrap_or_default();
    let stem = stem(name);
    folders.iter().any(|folder| TEST_FOLDERS.contains(folder))
        || stem.starts_with("test_")
        || stem.ends_with("_test")
        || name.contains(".test.")
        || name.contains(".spec.")
}

/// A file's name up to its first dot, or whole where it opens with one.
fn stem(name: &str) -> &str {
    match name.split_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => name,
    }
}

/// What a level's components were read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadFrom {
    /// `.logos/structure.toml` names them.
    Written,
    /// The packages' manifests do.
    Packages,
    /// The modules inside, put into groups by the uses between them.
    Uses,
    /// The modules inside, each on its own.
    Modules,
}

/// What a component is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Is {
    /// Named by a person, an agent or a manifest.
    Component,
    /// Modules put together by the uses between them.
    Group,
    /// One file, or a folder and the file of its name beside it.
    Module,
}

/// A component of a level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Component {
    /// What it is called, one component's alone on its level.
    pub name: String,
    /// What it is.
    pub is: Is,
    /// What it is for, where anybody wrote it.
    pub purpose: Option<String>,
    /// The folders and files it holds.
    pub holds: Vec<RepoPath>,
    /// Those of them another component of the level holds, inside its own.
    pub but: Vec<RepoPath>,
    /// How many of its files are code, tests left out.
    pub files: usize,
    /// Whether there is a level inside it.
    pub opens: bool,
}

/// Every use from the code of one component to that of another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Joined {
    /// The component using, by its place among the level's.
    pub from: usize,
    /// The one used.
    pub to: usize,
    /// How many uses.
    pub uses: u64,
    /// How many of them a compiler read.
    pub exact: u64,
}

/// A level of the structure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Level {
    /// What its components were read from.
    pub read_from: ReadFrom,
    /// The components, the most joined first.
    pub components: Vec<Component>,
    /// The uses between them, the most first.
    pub joined: Vec<Joined>,
    /// How many files of it are tests, benchmarks, examples and fixtures.
    pub tests: usize,
}

/// A structure: the code, and what was written of it.
#[derive(Debug)]
pub struct Structure<'a> {
    /// The code.
    pub code: &'a Code,
    /// What `.logos/structure.toml` names, where there is one.
    pub written: Option<&'a Written>,
    /// The packages the manifests name.
    pub packages: &'a [Package],
}

/// A component while its level is worked out: with the files it holds.
#[derive(Clone)]
struct Member {
    component: Component,
    files: Vec<usize>,
}

/// What a level is worked out inside of.
struct Scope {
    /// The component's name, `None` at the top.
    name: Option<String>,
    is: Is,
    holds: Vec<RepoPath>,
    files: Vec<usize>,
}

impl Structure<'_> {
    /// The level inside the component `at` names, from the top down.
    pub fn level(&self, at: &[String]) -> Result<Level, NoLevel> {
        let mut scope = Scope {
            name: None,
            is: Is::Component,
            holds: vec![RepoPath::root()],
            files: (0..self.code.files.len()).collect(),
        };
        for (deep, name) in at.iter().enumerate() {
            let (_, members, _) = self.members(&scope);
            let found = members
                .into_iter()
                .find(|member| member.component.name == *name)
                .ok_or_else(|| NoLevel::Unknown {
                    name: name.clone(),
                    within: at.get(..deep).unwrap_or_default().to_vec(),
                })?;
            scope = Scope {
                name: Some(found.component.name),
                is: found.component.is,
                holds: found.component.holds,
                files: found.files,
            };
        }
        if scope.is == Is::Module && scope.name.is_some() {
            return Err(NoLevel::Module {
                name: at.last().cloned().unwrap_or_default(),
                holds: scope.holds,
            });
        }
        let (read_from, members, tests) = self.members(&scope);
        let joined = self.joined(&members);
        let mut weight = vec![0_u64; members.len()];
        for one in &joined {
            for end in [one.from, one.to] {
                weight[end] = weight[end].saturating_add(one.uses);
            }
        }
        let mut order: Vec<usize> = (0..members.len()).collect();
        order.sort_by_key(|&one| std::cmp::Reverse(weight[one]));
        let mut place = vec![0; members.len()];
        for (at, &one) in order.iter().enumerate() {
            place[one] = at;
        }
        let mut joined: Vec<Joined> = joined
            .into_iter()
            .map(|one| Joined {
                from: place[one.from],
                to: place[one.to],
                ..one
            })
            .collect();
        joined.sort_by_key(|one| (std::cmp::Reverse(one.uses), one.from, one.to));
        let components = order
            .iter()
            .map(|&one| {
                let member = &members[one];
                Component {
                    opens: self.opens(member),
                    ..member.component.clone()
                }
            })
            .collect();
        Ok(Level {
            read_from,
            components,
            joined,
            tests,
        })
    }

    /// Where what was written no longer fits the code, each in words.
    pub fn unfit(&self) -> Vec<String> {
        let Some(written) = self.written else {
            return Vec::new();
        };
        // Every path code is at or under, so that each one written is looked
        // up once however many files there are.
        let mut there: HashSet<&str> = HashSet::new();
        for file in &self.code.files {
            let mut path = file.path.as_str();
            while there.insert(path) {
                let Some((above, _)) = path.rsplit_once('/') else {
                    break;
                };
                path = above;
            }
        }
        let mut said = Vec::new();
        for one in written.components() {
            if let Some(within) = &one.within {
                let above = written
                    .components()
                    .iter()
                    .find(|other| other.name == *within);
                let holds: Option<Vec<RepoPath>> =
                    above.map(|above| above.holds.clone()).or_else(|| {
                        self.packages
                            .iter()
                            .find(|package| package.name == *within)
                            .map(|package| vec![package.at.clone()])
                    });
                match holds {
                    None => said.push(format!(
                        "`{}` is written within `{within}`, which is no component and no package",
                        one.name
                    )),
                    Some(holds) => said.extend(
                        one.holds
                            .iter()
                            .filter(|path| !holds.iter().any(|above| covers(above, path)))
                            .map(|path| {
                                format!(
                                    "`{}` holds `{}`, which is outside `{within}`",
                                    one.name,
                                    path.as_str()
                                )
                            }),
                    ),
                }
            }
            said.extend(
                one.holds
                    .iter()
                    .filter(|path| !path.is_root() && !there.contains(path.as_str()))
                    .map(|path| {
                        format!(
                            "`{}` holds `{}`, and no code is there now",
                            one.name,
                            path.as_str()
                        )
                    }),
            );
        }
        let more = said.len().saturating_sub(UNFIT_MOST);
        if more > 0 {
            said.truncate(UNFIT_MOST);
            said.push(format!("{more} more like these"));
        }
        said
    }

    /// Whether there is a level inside `member`: one of two components at
    /// the least.
    fn opens(&self, member: &Member) -> bool {
        if member.component.is == Is::Module {
            return false;
        }
        let (_, inside, _) = self.members(&Scope {
            name: Some(member.component.name.clone()),
            is: member.component.is,
            holds: member.component.holds.clone(),
            files: member.files.clone(),
        });
        inside.len() > 1
    }

    /// The components inside `scope`, and how many of its files are tests.
    fn members(&self, scope: &Scope) -> (ReadFrom, Vec<Member>, usize) {
        let (tests, code): (Vec<usize>, Vec<usize>) = scope
            .files
            .iter()
            .partition(|&&file| self.code.files[file].test);
        // Where there is nothing but tests, they are what it is made of.
        let (files, tests) = match code.is_empty() {
            true => (tests, 0),
            false => (code, tests.len()),
        };
        let named: Vec<Component> = match (scope.is, self.written) {
            (Is::Component, Some(written)) => written
                .inside(scope.name.as_deref())
                .map(|one| component(&one.name, one.purpose.as_deref(), one.holds.clone()))
                .collect(),
            _ => Vec::new(),
        };
        if !named.is_empty() {
            return (ReadFrom::Written, self.placed(named, files), tests);
        }
        if scope.name.is_none() && self.packages.len() > 1 {
            let mut taken = HashSet::new();
            let packages = self
                .packages
                .iter()
                .map(|package| {
                    let name = match taken.insert(package.name.as_str()) {
                        true => package.name.clone(),
                        false => package.at.as_str().to_owned(),
                    };
                    component(&name, package.purpose.as_deref(), vec![package.at.clone()])
                })
                .collect();
            return (ReadFrom::Packages, self.placed(packages, files), tests);
        }
        let modules = self.modules(scope, &files);
        if scope.is == Is::Group || modules.len() <= MODULES_MOST {
            return (ReadFrom::Modules, modules, tests);
        }
        let groups = self.groups(&modules);
        match groups.len() > 1 {
            true => (ReadFrom::Uses, groups, tests),
            false => (ReadFrom::Modules, modules, tests),
        }
    }

    /// Each of `files` in the component of `named` whose path to it is the
    /// longest, what none holds in one more; a component left with no file
    /// is none.
    fn placed(&self, named: Vec<Component>, files: Vec<usize>) -> Vec<Member> {
        let mut members: Vec<Member> = named
            .into_iter()
            .map(|component| Member {
                component,
                files: Vec::new(),
            })
            .collect();
        let mut held: HashMap<RepoPath, usize> = HashMap::new();
        for (at, member) in members.iter().enumerate() {
            for path in &member.component.holds {
                held.entry(path.clone()).or_insert(at);
            }
        }
        let mut rest = Vec::new();
        for file in files {
            let holding =
                std::iter::successors(Some(self.code.files[file].path.clone()), RepoPath::parent)
                    .find_map(|path| held.get(&path).copied());
            match holding {
                Some(at) => members[at].files.push(file),
                None => rest.push(file),
            }
        }
        for (path, &at) in &held {
            let above = std::iter::successors(path.parent(), RepoPath::parent)
                .find_map(|path| held.get(&path).copied());
            if let Some(above) = above.filter(|&above| above != at) {
                members[above].component.but.push(path.clone());
            }
        }
        if !rest.is_empty() {
            let holds = rest
                .iter()
                .map(|&file| self.code.files[file].path.clone())
                .collect();
            members.push(Member {
                component: component(EVERYTHING_ELSE, None, holds),
                files: rest,
            });
        }
        members.retain(|member| !member.files.is_empty());
        for member in &mut members {
            member.component.but.sort();
            member.component.files = member.files.len();
        }
        members
    }

    /// `files` as the modules they make: each file or folder right inside
    /// the one place `scope` holds, or each place where it holds several, a
    /// folder and the file of its name beside it one module.
    fn modules(&self, scope: &Scope, files: &[usize]) -> Vec<Member> {
        let entries: HashSet<(Option<RepoPath>, &str)> = scope
            .holds
            .iter()
            .map(|path| (path.parent(), stem(path.name().unwrap_or_default())))
            .collect();
        let inside = entries.len() == 1;
        // By the folder a module is in and its name there.
        let mut found: BTreeMap<(RepoPath, String), Vec<(RepoPath, usize)>> = BTreeMap::new();
        for held in &scope.holds {
            let under: Vec<usize> = files
                .iter()
                .copied()
                .filter(|&file| covers(held, &self.code.files[file].path))
                .collect();
            let base = match inside {
                true => self.opened(held, &under),
                false => held.parent().unwrap_or_else(RepoPath::root),
            };
            for file in under {
                let path = &self.code.files[file].path;
                let base = match (inside, path == held) {
                    (true, true) => held.parent().unwrap_or_else(RepoPath::root),
                    _ => base.clone(),
                };
                let (base, module) = self.module_of(&base, path);
                let Some(name) = module.name() else { continue };
                let key = (base, stem(name).to_owned());
                let held = found.entry(key).or_default();
                if !held.iter().any(|(_, held)| *held == file) {
                    held.push((module.clone(), file));
                }
            }
        }
        let mut times: HashMap<String, usize> = HashMap::new();
        for (_, name) in found.keys() {
            let times = times.entry(name.clone()).or_default();
            *times = times.saturating_add(1);
        }
        found
            .into_iter()
            .map(|((base, name), held)| {
                let name = match times.get(&name) {
                    Some(1) | None => name,
                    Some(_) if base.is_root() => name,
                    Some(_) => format!("{}/{name}", base.as_str()),
                };
                let mut holds: Vec<RepoPath> = held.iter().map(|(path, _)| path.clone()).collect();
                holds.sort();
                holds.dedup();
                let files: Vec<usize> = held.into_iter().map(|(_, file)| file).collect();
                let mut component = component(&name, None, holds);
                component.is = Is::Module;
                component.files = files.len();
                Member { component, files }
            })
            .collect()
    }

    /// The module `path` is of where modules are right inside `base`, and
    /// the folder it is in: a source folder among them opened.
    fn module_of(&self, base: &RepoPath, path: &RepoPath) -> (RepoPath, RepoPath) {
        let below = path.parts().skip(base.parts().count());
        let mut base = base.clone();
        for part in below {
            let Ok(next) = base.child(part) else { break };
            if next == *path || !SOURCE_FOLDERS.contains(&part) {
                return (base, next);
            }
            base = next;
        }
        (base, path.clone())
    }

    /// `held`, or the folder inside it that holds every one of `files` and
    /// something beside it.
    fn opened(&self, held: &RepoPath, files: &[usize]) -> RepoPath {
        let mut at = held.clone();
        loop {
            let deep = at.parts().count();
            let mut next: Option<&str> = None;
            for &file in files {
                let path = &self.code.files[file].path;
                let mut below = path.parts().skip(deep);
                let (first, more) = (below.next(), below.next().is_some());
                match (first, next) {
                    (Some(first), None) if more => next = Some(first),
                    (Some(first), Some(before)) if more && first == before => {}
                    _ => return at,
                }
            }
            match next.and_then(|next| at.child(next).ok()) {
                Some(next) => at = next,
                None => return at,
            }
        }
    }

    /// `modules` put into groups by the uses between them.
    fn groups(&self, modules: &[Member]) -> Vec<Member> {
        let mut uses: BTreeMap<(usize, usize), u64> = BTreeMap::new();
        for one in self.joined(modules) {
            uses.insert((one.from, one.to), one.uses);
        }
        let grouped = grouping::grouped(modules.len(), &uses);
        let as_group = |group: &[usize], lone: bool| match group {
            [only] => modules[*only].clone(),
            _ => {
                let members: Vec<&Member> = group.iter().map(|&one| &modules[one]).collect();
                self.group(&members, lone)
            }
        };
        let mut groups: Vec<Member> = grouped
            .together
            .iter()
            .map(|group| as_group(group, false))
            .collect();
        if !grouped.alone.is_empty() {
            groups.push(as_group(&grouped.alone, true));
        }
        groups
    }

    /// `modules` as one group, called by its largest module, or by none
    /// where they have nothing to do with each other.
    fn group(&self, modules: &[&Member], lone: bool) -> Member {
        let size = |member: &Member| {
            member
                .files
                .iter()
                .map(|&file| self.code.files[file].parts)
                .fold(0, usize::saturating_add)
        };
        let largest = modules
            .iter()
            .max_by_key(|member| (size(member), std::cmp::Reverse(&member.component.name)))
            .map(|member| member.component.name.as_str())
            .unwrap_or_default();
        let name = match lone {
            true => LONE.to_owned(),
            false => format!("{largest} +{}", modules.len().saturating_sub(1)),
        };
        let mut holds: Vec<RepoPath> = modules
            .iter()
            .flat_map(|member| member.component.holds.iter().cloned())
            .collect();
        holds.sort();
        let files: Vec<usize> = modules
            .iter()
            .flat_map(|member| member.files.iter().copied())
            .collect();
        let mut component = component(&name, None, holds);
        component.is = Is::Group;
        component.files = files.len();
        Member { component, files }
    }

    /// The uses between `members`, those inside one left out.
    fn joined(&self, members: &[Member]) -> Vec<Joined> {
        let mut member_of: HashMap<usize, usize> = HashMap::new();
        for (at, member) in members.iter().enumerate() {
            member_of.extend(member.files.iter().map(|&file| (file, at)));
        }
        let mut summed: BTreeMap<(usize, usize), Counted> = BTreeMap::new();
        for (&(from, to), counted) in &self.code.uses {
            let (Some(&from), Some(&to)) = (member_of.get(&from), member_of.get(&to)) else {
                continue;
            };
            if from == to {
                continue;
            }
            let held = summed.entry((from, to)).or_default();
            held.uses = held.uses.saturating_add(counted.uses);
            held.exact = held.exact.saturating_add(counted.exact);
        }
        summed
            .into_iter()
            .map(|((from, to), counted)| Joined {
                from,
                to,
                uses: counted.uses,
                exact: counted.exact,
            })
            .collect()
    }
}

fn component(name: &str, purpose: Option<&str>, holds: Vec<RepoPath>) -> Component {
    Component {
        name: name.to_owned(),
        is: Is::Component,
        purpose: purpose.map(str::to_owned),
        holds,
        but: Vec::new(),
        files: 0,
        opens: false,
    }
}

/// Whether `path` is `held` or inside it.
fn covers(held: &RepoPath, path: &RepoPath) -> bool {
    held.is_root()
        || path
            .as_str()
            .strip_prefix(held.as_str())
            .is_some_and(|below| below.is_empty() || below.starts_with('/'))
}

/// Why there is no level where one was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoLevel {
    /// No component of the level named has the name.
    Unknown {
        /// The name.
        name: String,
        /// The components it was looked for inside of, from the top down.
        within: Vec<String>,
    },
    /// It is a module, which is made of files and what is in them.
    Module {
        /// Its name.
        name: String,
        /// Where it is.
        holds: Vec<RepoPath>,
    },
}

impl fmt::Display for NoLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown { name, within } if within.is_empty() => {
                write!(f, "`{name}` is no component at the top")
            }
            Self::Unknown { name, within } => {
                write!(f, "`{name}` is no component of `{}`", within.join("/"))
            }
            Self::Module { name, holds } => {
                let at = holds.first().map(RepoPath::as_str).unwrap_or_default();
                write!(
                    f,
                    "`{name}` is one module, and no component is inside it: `logos graph {at}` draws what it holds"
                )
            }
        }
    }
}

impl std::error::Error for NoLevel {}
