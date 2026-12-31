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
const USAGE: &str = "usage: cargo xtask lines";

fn main() -> Result<ExitCode> {
    match env::args().nth(1).as_deref() {
        Some("lines") => lines(),
        _ => bail!(USAGE),
    }
}

/// Test code is a file named `tests.rs` or anything below a `tests` folder.
fn limits(name: &str) -> Limits {
    let path = Path::new(name);
    let is_test = path.file_name().is_some_and(|file| file == "tests.rs")
        || path.components().any(|part| part.as_os_str() == "tests");

    if is_test { TESTS } else { SOURCE }
}

/// The folder of the workspace.
fn root() -> Result<PathBuf> {
    let manifest = env::var_os("CARGO_MANIFEST_DIR").context("run through `cargo xtask`")?;
    let mut root = PathBuf::from(manifest);

    root.pop();

    Ok(root)
}

fn lines() -> Result<ExitCode> {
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

    let mut failed = false;

    for name in String::from_utf8(listing.stdout)?.split_terminator('\0') {
        let source = match fs::read_to_string(root.join(name)) {
            Ok(source) => source,
            // Deleted, but the deletion is not staged yet.
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(error).with_context(|| format!("cannot read {name}")),
        };
        let count = source.lines().count();
        let Limits { soft, hard } = limits(name);

        if count > hard {
            eprintln!("error: {name}: {count} lines, the limit is {hard}; split it");
            failed = true;
        } else if count > soft {
            eprintln!("warning: {name}: {count} lines, over {soft}; look for a split");
        }
    }

    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}
