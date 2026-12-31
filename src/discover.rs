//! Finds the files to analyze.
//!
//! - A file named on the command line is analyzed whatever its extension.
//!   A named path that is neither a regular file nor a directory (a FIFO,
//!   device or socket, for example) is reported as a failed input instead
//!   of being opened, so the linter never blocks reading a special file.
//! - A directory is searched recursively for files whose extension is `sql`
//!   in any letter case.
//! - Entries are visited in byte order of their names, so output order does
//!   not depend on the file system.
//! - Symbolic links are followed. A directory reached a second time (through
//!   a link cycle or a second link) is skipped, and a file reached twice is
//!   analyzed once, under the first path.
//! - Displayed paths start with the argument as given and continue with `/`
//!   separators on every platform, so a relative argument gives stable
//!   relative paths.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// A file to analyze.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFile {
    /// The path shown in output.
    pub display: String,
    /// The path used to read the file.
    pub path: PathBuf,
}

/// An input that could not be listed or read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub path: String,
    pub message: String,
}

#[derive(Default)]
struct Walker {
    files: Vec<SourceFile>,
    failures: Vec<Failure>,
    seen_dirs: HashSet<PathBuf>,
    seen_files: HashSet<PathBuf>,
}

fn display_of(path: &Path) -> String {
    let text = path.to_string_lossy();
    let text = if cfg!(windows) {
        text.replace('\\', "/")
    } else {
        text.into_owned()
    };
    match text.strip_prefix("./") {
        Some(rest) if !rest.is_empty() => rest.to_string(),
        _ => text,
    }
}

fn join(display: &str, name: &str) -> String {
    // The current directory itself contributes no prefix: children of `.`
    // or `./` are reported as `q/a.sql`, the same name a named
    // `./q/a.sql` gets from `display_of`, never `./q/a.sql`.
    if display == "." || display == "./" {
        name.to_string()
    } else if display.ends_with('/') {
        format!("{display}{name}")
    } else {
        format!("{display}/{name}")
    }
}

fn is_sql(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("sql"))
}

impl Walker {
    fn fail(&mut self, display: &str, message: impl Into<String>) {
        self.failures.push(Failure {
            path: display.to_string(),
            message: message.into(),
        });
    }

    fn add_file(&mut self, display: String, path: PathBuf) {
        let key = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if self.seen_files.insert(key) {
            self.files.push(SourceFile { display, path });
        }
    }

    fn walk_dir(&mut self, display: &str, path: &Path) {
        match fs::canonicalize(path) {
            Ok(real) => {
                if !self.seen_dirs.insert(real) {
                    return;
                }
            }
            Err(e) => return self.fail(display, format!("cannot resolve directory: {e}")),
        }
        let entries = match fs::read_dir(path) {
            Ok(entries) => entries,
            Err(e) => return self.fail(display, format!("cannot list directory: {e}")),
        };
        let mut names = Vec::new();
        for entry in entries {
            match entry {
                Ok(e) => names.push(e.file_name()),
                Err(e) => self.fail(display, format!("cannot list directory: {e}")),
            }
        }
        names.sort_by(|a, b| a.as_encoded_bytes().cmp(b.as_encoded_bytes()));
        for name in names {
            let child = path.join(&name);
            let child_display = join(display, &name.to_string_lossy());
            match fs::metadata(&child) {
                Ok(m) if m.is_dir() => self.walk_dir(&child_display, &child),
                Ok(m) if m.is_file() => {
                    if is_sql(&name.to_string_lossy()) {
                        self.add_file(child_display, child);
                    }
                }
                Ok(_) => {}
                Err(e) => {
                    if is_sql(&name.to_string_lossy()) {
                        self.fail(&child_display, format!("cannot read file: {e}"));
                    }
                }
            }
        }
    }
}

/// Lists the files under `paths`, in order, with any inputs that failed.
pub fn discover(paths: &[PathBuf]) -> (Vec<SourceFile>, Vec<Failure>) {
    let mut w = Walker::default();
    for path in paths {
        let display = display_of(path);
        match fs::metadata(path) {
            Ok(m) if m.is_dir() => w.walk_dir(&display, path),
            // `fs::metadata` follows links, so a link to a regular file is
            // accepted here exactly as before.
            Ok(m) if m.is_file() => w.add_file(display, path.clone()),
            Ok(_) => w.fail(
                &display,
                "not a regular file or directory; special files are not analyzed",
            ),
            Err(e) => w.fail(&display, format!("cannot read path: {e}")),
        }
    }
    (w.files, w.failures)
}
