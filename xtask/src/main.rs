//! Repository checks that rustfmt, clippy and `style` cannot do.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::{env, fs};

use anyhow::{Context as _, Result, bail, ensure};

/// Lines a Rust file should not and must not exceed.
struct Limits {
    soft: usize,
    hard: usize,
}

const SOURCE: Limits = Limits {
    soft: 1000,
    hard: 1500,
};
const TESTS: Limits = Limits {
    soft: 1500,
    hard: 2000,
};
const TEST_FILE: &str = "tests.rs";
const TEST_FOLDER: &str = "tests";
/// How inline tests start in a Rust file.
const TEST_MARKERS: [&str; 2] = ["#[test]", "mod tests {"];

/// Crates that run on a server without a display, with the features they run with.
const HEADLESS: [(&str, &[&str]); 7] = [
    ("forager-net", &[]),
    ("forager-protocol", &[]),
    ("forager-assets", &[]),
    ("forager-save", &[]),
    ("forager-sim", &[]),
    ("forager-server", &[]),
    ("forager", &["--no-default-features"]),
];
/// What only the client may depend on.
const GRAPHICAL: [&str; 2] = ["macroquad", "miniquad"];

const USAGE: &str = "usage: cargo xtask lines | headless | tests";

fn main() -> Result<ExitCode> {
    match env::args().nth(1).as_deref() {
        Some("lines") => lines(),
        Some("headless") => headless(),
        Some("tests") => inline_tests(),
        _ => bail!(USAGE),
    }
}

fn lines() -> Result<ExitCode> {
    let mut failed = false;

    for (name, source) in sources()? {
        let count = source.lines().count();
        let Limits { soft, hard } = if is_test_file(&name) { TESTS } else { SOURCE };

        if count > hard {
            eprintln!("error: {name}: {count} lines, the limit is {hard}; split it");
            failed = true;
        } else if count > soft {
            eprintln!("warning: {name}: {count} lines, over {soft}; look for a split");
        }
    }

    Ok(exit_code(failed))
}

/// Tests live in their own files, so that code and tests can be read apart.
fn inline_tests() -> Result<ExitCode> {
    let mut failed = false;

    for (name, source) in sources()? {
        if is_test_file(&name) {
            continue;
        }

        for (index, line) in source.lines().enumerate() {
            let line = line.trim_start();

            if TEST_MARKERS.iter().any(|marker| line.starts_with(marker)) {
                let number = index + 1;

                eprintln!("error: {name}:{number}: inline test; move it to a test file");
                failed = true;
            }
        }
    }

    Ok(exit_code(failed))
}

fn headless() -> Result<ExitCode> {
    let root = root()?;
    let mut failed = false;

    for (package, features) in HEADLESS {
        let tree = Command::new("cargo")
            .args(["tree", "--package", package])
            .args(["--edges", "normal", "--prefix", "none"])
            .args(features)
            .current_dir(&root)
            .stderr(Stdio::inherit())
            .output()
            .context("cannot run cargo tree")?;

        ensure!(tree.status.success(), "cargo tree failed for {package}");

        for line in String::from_utf8(tree.stdout)?.lines() {
            let name = line.split(' ').next().unwrap_or_default();

            if GRAPHICAL.contains(&name) {
                eprintln!("error: {package} depends on {name}, which needs a display");
                failed = true;
            }
        }
    }

    Ok(exit_code(failed))
}

fn exit_code(failed: bool) -> ExitCode {
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// Test code is a file named `tests.rs` or anything below a `tests` folder.
fn is_test_file(name: &str) -> bool {
    let path = Path::new(name);

    path.file_name().is_some_and(|file| file == TEST_FILE)
        || path
            .components()
            .any(|part| part.as_os_str() == TEST_FOLDER)
}

/// The folder of the workspace.
fn root() -> Result<PathBuf> {
    let manifest = env::var_os("CARGO_MANIFEST_DIR").context("run through `cargo xtask`")?;
    let mut root = PathBuf::from(manifest);

    root.pop();

    Ok(root)
}

/// Every Rust file of the workspace with its content, as paths below the root.
fn sources() -> Result<Vec<(String, String)>> {
    let root = root()?;

    // Untracked files count too: they are checked before they are first committed.
    let listing = Command::new("git")
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .args(["--deduplicate", "--", "*.rs"])
        .current_dir(&root)
        .stderr(Stdio::inherit())
        .output()
        .context("cannot run git")?;

    ensure!(listing.status.success(), "git ls-files failed");

    let mut sources = Vec::new();

    for name in String::from_utf8(listing.stdout)?.split_terminator('\0') {
        match fs::read_to_string(root.join(name)) {
            Ok(source) => sources.push((name.to_owned(), source)),
            // Deleted, but the deletion is not staged yet.
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error).with_context(|| format!("cannot read {name}")),
        }
    }

    Ok(sources)
}
