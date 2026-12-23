//! What the site shows is built into it: the figures, and the code that the docs are cut from.

use std::fmt::Write as _;
use std::fs::{read_dir, read_to_string, write};
use std::path::{Path, PathBuf};

fn main() {
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    for path in [
        "../docs",
        "../examples",
        "../templates",
        "../Cargo.toml",
        "../changelog.d/unreleased",
        "build.rs",
        "src",
    ] {
        println!("cargo::rerun-if-changed={path}");
    }

    let mut figures = Vec::new();
    files(Path::new("../docs"), "svg", &mut figures);
    let mut examples = Vec::new();
    files(Path::new("../examples"), "rs", &mut examples);
    files(Path::new("../examples"), "css", &mut examples);
    files(Path::new("../templates"), "html", &mut examples);
    files(Path::new("../site/src"), "rs", &mut examples);
    let embedded = [("FIGURES", figures), ("EXAMPLES", examples)].map(|(name, files)| {
        let mut list = format!("pub const {name}: &[(&str, &str)] = &[\n");
        for file in files {
            let name = file.strip_prefix("..").unwrap().display().to_string();
            let path = file.canonicalize().unwrap().display().to_string();
            writeln!(list, "    ({name:?}, include_str!({path:?})),").unwrap();
        }
        list + "];\n"
    });
    // GitHub names the commit that it builds. Anywhere else what is built may be in none.
    println!("cargo::rerun-if-env-changed=GITHUB_SHA");
    let version = version();
    let built = format!(
        "pub const VERSION: &str = {version:?};\npub const AHEAD_OF: Option<&str> = {:?};\npub const COMMIT: Option<&str> = {:?};\n",
        is_ahead().then_some(&version),
        std::env::var("GITHUB_SHA").ok()
    );
    write(out.join("embedded.rs"), embedded.concat() + &built).unwrap();
}

/// The version that crates.io has.
fn version() -> String {
    let manifest = read_to_string("../Cargo.toml").unwrap();
    let mut lines = manifest.lines();
    let version = lines.find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"'));
    version.expect("the crates have a version").to_owned()
}

/// Whether there are changes to the crate that wait for the next one. What is internal makes no difference to whoever uses
/// it.
fn is_ahead() -> bool {
    let folder = Path::new("../changelog.d/unreleased");
    let mut waiting = Vec::new();
    if folder.is_dir() {
        files(folder, "md", &mut waiting);
    }
    waiting.retain(|entry| !entry.starts_with(folder.join("internal")));
    !waiting.is_empty()
}

/// Every file of a kind in a folder, in an order that is always the same.
fn files(folder: &Path, kind: &str, all: &mut Vec<PathBuf>) {
    let entries = read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
    let mut entries: Vec<_> = entries.collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            files(&path, kind, all);
        } else if path.extension().is_some_and(|is| is == kind) {
            all.push(path);
        }
    }
}
