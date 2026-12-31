//! Keeps qualification/expected in step with the code: the packaged binary
//! is checked against these files on every advertised target.

use std::path::Path;
use std::process::Command;

#[test]
fn qualification_expectations_match_the_current_binary() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let input = root.join("qualification/input");
    let expected = root.join("qualification/expected");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_cubrid-sql-lint"))
            .args(args)
            .current_dir(&input)
            .output()
            .unwrap()
    };
    let json = run(&["check", "queries", "--no-config", "--format", "json"]);
    let text = run(&["check", "queries", "--no-config"]);
    let rules = run(&["rules"]);
    let read = |name: &str| std::fs::read_to_string(expected.join(name)).unwrap();
    let hint =
        "run scripts/qualify.sh target/release/cubrid-sql-lint --update after a deliberate change";
    assert_eq!(
        String::from_utf8_lossy(&json.stdout),
        read("check.json"),
        "{hint}"
    );
    assert_eq!(
        String::from_utf8_lossy(&text.stdout),
        read("check.txt"),
        "{hint}"
    );
    assert_eq!(
        String::from_utf8_lossy(&rules.stdout),
        read("rules.txt"),
        "{hint}"
    );
    assert_eq!(
        json.status.code().unwrap().to_string(),
        read("exit-code.txt").trim(),
        "{hint}"
    );
}
