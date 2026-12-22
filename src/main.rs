//! Command-line interface. See docs/CLI.md.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use cubrid_sql_lint::discover::discover;
use cubrid_sql_lint::report::{FileResult, Report, exit};
use cubrid_sql_lint::settings::CONFIG_FILE_NAME;
use cubrid_sql_lint::{RULES, Settings, lint_with};

#[derive(Parser)]
#[command(
    name = "cubrid-sql-lint",
    version,
    about = "Offline static analysis for CUBRID SQL"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Analyze SQL files and directories.
    Check(CheckArgs),
    /// List the rules with their identifiers and default levels.
    Rules,
}

#[derive(clap::Args)]
struct CheckArgs {
    /// Files and directories to analyze. Directories are searched for *.sql files.
    #[arg(required = true, value_name = "PATH")]
    paths: Vec<PathBuf>,

    /// Output format.
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,

    /// Configuration file. Without it, ./cubrid-sql-lint.toml is used when present.
    #[arg(long, value_name = "FILE", conflicts_with = "no_config")]
    config: Option<PathBuf>,

    /// Ignore ./cubrid-sql-lint.toml.
    #[arg(long)]
    no_config: bool,

    /// Set a rule's level, overriding the configuration file. Repeatable.
    #[arg(long = "rule", value_name = "ID=LEVEL")]
    rules: Vec<String>,

    /// Lowest rule severity that fails the check, overriding the configuration file.
    #[arg(long, value_name = "SEVERITY")]
    fail_on: Option<String>,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
}

fn settings_for(args: &CheckArgs) -> Result<Settings, String> {
    let mut settings = Settings::default();
    let default_path = Path::new(CONFIG_FILE_NAME);
    if let Some(path) = &args.config {
        settings.apply_file(path).map_err(|e| e.to_string())?;
    } else if !args.no_config && default_path.is_file() {
        settings
            .apply_file(default_path)
            .map_err(|e| e.to_string())?;
    }
    for setting in &args.rules {
        settings
            .apply_override(setting)
            .map_err(|e| format!("--rule: {e}"))?;
    }
    if let Some(f) = &args.fail_on {
        settings
            .apply_fail_on(f)
            .map_err(|e| format!("--fail-on: {e}"))?;
    }
    Ok(settings)
}

fn check(args: CheckArgs) -> u8 {
    let settings = match settings_for(&args) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {e}");
            eprintln!("Correct the configuration and run the check again; no files were analyzed.");
            return exit::FAILURE;
        }
    };
    let (files, mut failures) = discover(&args.paths);
    let mut report = Report::default();
    for file in files {
        match std::fs::read(&file.path) {
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(source) => {
                    let output = lint_with(&source, &settings);
                    report.files.push(FileResult {
                        path: file.display,
                        source,
                        output,
                    });
                }
                Err(_) => failures.push(cubrid_sql_lint::discover::Failure {
                    path: file.display,
                    message: "file is not valid UTF-8".to_string(),
                }),
            },
            Err(e) => failures.push(cubrid_sql_lint::discover::Failure {
                path: file.display,
                message: format!("cannot read file: {e}"),
            }),
        }
    }
    report.failures = failures;
    for f in &report.failures {
        eprintln!("error: {}: {}", f.path, f.message);
    }
    let text = match args.format {
        Format::Text => report.to_text(&settings),
        Format::Json => report.to_json(&settings),
    };
    let mut stdout = std::io::stdout().lock();
    if stdout
        .write_all(text.as_bytes())
        .and_then(|_| stdout.flush())
        .is_err()
    {
        return exit::FAILURE;
    }
    let code = report.exit_code(&settings);
    if matches!(args.format, Format::Json) && code != exit::SUCCESS {
        eprintln!("{}", report.next_action(&settings));
    }
    code
}

fn list_rules() -> u8 {
    for r in RULES {
        println!(
            "{}  {:<16} {:<8} {}",
            r.id,
            r.name,
            r.default_severity.as_str(),
            r.summary
        );
    }
    exit::SUCCESS
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let code = match cli.command {
        Command::Check(args) => check(args),
        Command::Rules => list_rules(),
    };
    ExitCode::from(code)
}
