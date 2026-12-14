//! The third-party notices a Kaeso binary ships with: every crate it is built from, outside the workspace, with the
//! licence files that crate publishes. MIT, BSD, ISC, Apache-2.0 and the other licences Kaeso's dependencies use ask
//! that a copy of the program carries their copyright notice and licence text; this writes them from `cargo metadata`.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Metadata {
    pub packages: Vec<Package>,
    pub resolve: Option<Resolve>,
}

#[derive(Debug, Deserialize)]
pub struct Package {
    pub id: String,
    pub name: String,
    pub version: String,
    pub license: Option<String>,
    pub license_file: Option<String>,
    pub repository: Option<String>,
    pub source: Option<String>,
    pub manifest_path: PathBuf,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub targets: Vec<Target>,
}

#[derive(Debug, Deserialize)]
pub struct Target {
    #[serde(default)]
    pub kind: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Resolve {
    pub nodes: Vec<Node>,
}

#[derive(Debug, Deserialize)]
pub struct Node {
    pub id: String,
    #[serde(default)]
    pub deps: Vec<NodeDep>,
}

#[derive(Debug, Deserialize)]
pub struct NodeDep {
    pub pkg: String,
    #[serde(default)]
    pub dep_kinds: Vec<DepKind>,
}

#[derive(Debug, Deserialize)]
pub struct DepKind {
    pub kind: Option<String>,
}

/// Why no notices could be written.
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// The metadata was made with `--no-deps`, so it can't say what a binary is built from.
    NoResolve,
    /// No workspace package has this name.
    UnknownRoot(String),
    /// A crate publishes no licence file and its licence has no standard text here.
    NoText { krate: String, license: String },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoResolve => write!(
                f,
                "the metadata has no dependency graph; run cargo metadata without --no-deps"
            ),
            Self::UnknownRoot(name) => write!(f, "no workspace package is named {name}"),
            Self::NoText { krate, license } => {
                write!(
                    f,
                    "{krate} publishes no licence file, and there is no standard text for {license}"
                )
            }
        }
    }
}

impl std::error::Error for Error {}

/// The standard texts for crates that name their licence but publish no licence file.
const STANDARD_TEXTS: &[(&str, &str)] = &[
    ("MIT", include_str!("../texts/MIT.txt")),
    ("Apache-2.0", include_str!("../texts/Apache-2.0.txt")),
    ("BSD-3-Clause", include_str!("../texts/BSD-3-Clause.txt")),
    ("ISC", include_str!("../texts/ISC.txt")),
    ("MPL-2.0", include_str!("../texts/MPL-2.0.txt")),
    ("BSL-1.0", include_str!("../texts/BSL-1.0.txt")),
];

/// The crates outside the workspace that the named packages run with: their normal dependencies, followed through,
/// without build and development dependencies and without procedural macros, which run only while compiling.
pub fn shipped<'m>(metadata: &'m Metadata, roots: &[&str]) -> Result<Vec<&'m Package>, Error> {
    let resolve = metadata.resolve.as_ref().ok_or(Error::NoResolve)?;
    let by_id: HashMap<&str, &Package> = metadata
        .packages
        .iter()
        .map(|p| (p.id.as_str(), p))
        .collect();
    let nodes: HashMap<&str, &Node> = resolve.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut todo = Vec::new();
    for root in roots {
        let package = metadata
            .packages
            .iter()
            .find(|p| p.name == *root && p.source.is_none())
            .ok_or_else(|| Error::UnknownRoot((*root).to_owned()))?;
        todo.push(package.id.as_str());
    }
    let mut seen = BTreeSet::new();
    while let Some(id) = todo.pop() {
        if !seen.insert(id) {
            continue;
        }
        let Some(node) = nodes.get(id) else { continue };
        for dep in &node.deps {
            let normal = dep.dep_kinds.is_empty() || dep.dep_kinds.iter().any(|k| k.kind.is_none());
            let macro_only = by_id
                .get(dep.pkg.as_str())
                .is_some_and(|p| is_proc_macro(p));
            if normal && !macro_only {
                todo.push(dep.pkg.as_str());
            }
        }
    }
    let mut out: Vec<&Package> = seen
        .into_iter()
        .filter_map(|id| by_id.get(id).copied())
        .filter(|p| p.source.is_some())
        .collect();
    out.sort_by(|a, b| {
        (a.name.as_str(), a.version.as_str()).cmp(&(b.name.as_str(), b.version.as_str()))
    });
    Ok(out)
}

fn is_proc_macro(package: &Package) -> bool {
    !package.targets.is_empty()
        && package.targets.iter().all(|t| {
            t.kind
                .iter()
                .all(|k| k == "proc-macro" || k == "custom-build")
        })
}

/// Whether a file in a crate's folder holds its licence or notices: `LICENSE`, `LICENSE-MIT`, `COPYING`, `NOTICE`
/// and their variants, in any case.
pub fn is_licence_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let stem = lower.split(['-', '_', '.']).next().unwrap_or("");
    let text = !lower.ends_with(".rs") && !lower.ends_with(".html") && !lower.ends_with(".toml");
    text && matches!(
        stem,
        "license"
            | "licence"
            | "licenses"
            | "licences"
            | "copying"
            | "notice"
            | "copyright"
            | "unlicense"
    )
}

/// The licence files a crate publishes, by file name, read from its folder.
pub fn licence_files(
    package: &Package,
    read_dir: &dyn Fn(&Path) -> Vec<(String, String)>,
) -> Vec<(String, String)> {
    let dir = package.manifest_path.parent().unwrap_or(Path::new("."));
    let mut files: Vec<(String, String)> = read_dir(dir)
        .into_iter()
        .filter(|(name, _)| is_licence_file(name))
        .collect();
    if let Some(named) = &package.license_file
        && let Some(name) = Path::new(named).file_name().and_then(|n| n.to_str())
        && !files.iter().any(|(n, _)| n == name)
        && let Some(found) = read_dir(dir.join(named).parent().unwrap_or(dir))
            .into_iter()
            .find(|(n, _)| n == name)
    {
        files.push(found);
    }
    files.sort();
    files
}

/// The SPDX licence ids an expression names, such as `MIT` and `Apache-2.0` in `MIT OR Apache-2.0`.
pub fn licence_ids(expression: &str) -> Vec<&str> {
    expression
        .split(|c: char| c.is_whitespace() || c == '(' || c == ')' || c == '/')
        .filter(|w| !w.is_empty() && !matches!(*w, "AND" | "OR" | "WITH"))
        .filter(|w| !w.ends_with("-exception"))
        .collect()
}

/// The notices for these crates as one text file: each crate with its licence and the numbers of the texts it
/// publishes, then every distinct text once, under its number.
pub fn render(
    title: &str,
    packages: &[&Package],
    read_dir: &dyn Fn(&Path) -> Vec<(String, String)>,
) -> Result<String, Error> {
    let mut texts: Vec<(String, String)> = Vec::new();
    let mut numbers: HashMap<String, usize> = HashMap::new();
    let mut lines = String::new();
    for package in packages {
        let mut files = licence_files(package, read_dir);
        if files.is_empty() {
            let license = package.license.clone().unwrap_or_default();
            let (id, text) = licence_ids(&license)
                .into_iter()
                .find_map(|id| STANDARD_TEXTS.iter().find(|(known, _)| *known == id))
                .ok_or_else(|| Error::NoText {
                    krate: format!("{} {}", package.name, package.version),
                    license: license.clone(),
                })?;
            let holders = if package.authors.is_empty() {
                format!("the {} authors", package.name)
            } else {
                package.authors.join(", ")
            };
            files.push((
                format!("{id}, standard text"),
                format!("Copyright (c) {holders}\n\n{}", text.trim_end()),
            ));
        }
        let mut refs = Vec::new();
        for (name, text) in files {
            let text = text.trim_end().replace("\r\n", "\n");
            let key = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let n = *numbers.entry(key).or_insert_with(|| {
                texts.push((
                    format!("{} {}, {name}", package.name, package.version),
                    text,
                ));
                texts.len()
            });
            refs.push(format!("[{n}]"));
        }
        let license = package.license.as_deref().unwrap_or("see its licence file");
        let repo = package
            .repository
            .as_deref()
            .map(|r| format!(", {r}"))
            .unwrap_or_default();
        let _ = writeln!(
            lines,
            "{} {}: {license}{repo}; {}",
            package.name,
            package.version,
            refs.join(" ")
        );
    }
    let mut out = String::new();
    let _ = writeln!(out, "{title}\n");
    let _ = writeln!(
        out,
        "This program is built from the {} third-party crates below, each under its own licence. Each line names the\nlicence texts the crate publishes, which follow the list, each once. Kaeso itself is under the MIT License; see\nLICENSE and NOTICE.md.\n",
        packages.len()
    );
    out.push_str(&lines);
    for (n, (from, text)) in texts.iter().enumerate() {
        let _ = writeln!(
            out,
            "\n{}\n[{}] {from}\n{}\n\n{text}",
            "=".repeat(78),
            n + 1,
            "=".repeat(78)
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
