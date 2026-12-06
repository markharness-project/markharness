use clap::{Parser, Subcommand};

use crate::judge::{self, DanglingReason, State};
use crate::{exec, init, strictdoc, validate, workspace};

#[derive(Parser)]
#[command(name = "markharness", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create the .markharness/ directory in the current directory
    Init,
    /// List the judgment states of requirements and features
    Status {
        /// Exit with 1 if any of these states exist (comma-separated)
        #[arg(long, value_delimiter = ',', value_parser = parse_state)]
        fail_on: Vec<State>,
    },
}

/// 終了コード: 0 問題なし、1 状態または構造エラー、2 入力不正。
pub fn run() -> i32 {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => {
            let _ = e.print();
            return if e.use_stderr() { 2 } else { 0 };
        }
    };
    let root = match std::env::current_dir() {
        Ok(p) => p,
        Err(e) => return fail(format!("cannot determine the current directory: {e}")),
    };
    match cli.command {
        Command::Init => match exec::execute(&init::plan(&root)) {
            Ok(()) => 0,
            Err(e) => fail(e),
        },
        Command::Status { fail_on } => status(&root, &fail_on),
    }
}

fn parse_state(s: &str) -> Result<State, String> {
    if let Some((_, state)) = State::NAMES.iter().find(|(name, _)| *name == s) {
        return Ok(*state);
    }
    let reason = match s {
        // 判定をまだ実装していない状態。MVP の途中で足していく。
        "unreviewed" | "suspect" | "unguaranteed" | "binding_stale" => {
            "is not available in this version"
        }
        "accepted_with_unknowns" => "is informational and cannot be used",
        _ => "is not a state name",
    };
    let names: Vec<&str> = State::NAMES.iter().map(|(n, _)| *n).collect();
    Err(format!(
        "{s:?} {reason}; expected one of: {}",
        names.join(", ")
    ))
}

fn status(root: &std::path::Path, fail_on: &[State]) -> i32 {
    let mut ws = match workspace::load(root) {
        Ok(ws) => ws,
        Err(e) => return fail(e),
    };
    let cross_file = validate::validate(&ws);
    ws.errors.extend(cross_file);
    if let Err(e) = strictdoc::resolve(root, &mut ws) {
        return fail(e);
    }
    if !ws.errors.is_empty() {
        for e in &ws.errors {
            eprintln!("structure error: {e}");
        }
        return 1;
    }
    let report = judge::judge(&ws);
    print_report(&report);
    if fail_on.iter().any(|s| report.present().contains(s)) {
        1
    } else {
        0
    }
}

fn print_report(report: &judge::Report) {
    for r in &report.requirements {
        let mut tags = Vec::new();
        if r.unsatisfied {
            tags.push("unsatisfied");
        }
        if r.accepted_with_unknowns {
            tags.push("accepted_with_unknowns");
        }
        if tags.is_empty() {
            println!("{}", r.id);
        } else {
            println!("{} [{}]", r.id, tags.join(", "));
        }
        for (feature, reason) in &r.dangling {
            let DanglingReason::Rejected = reason;
            println!("  {feature}: dangling (the requirement is rejected)");
        }
    }
    for (uid, features) in &report.missing {
        println!("(missing requirement {uid})");
        for feature in features {
            println!("  {feature}: dangling (the requirement {uid} does not exist)");
        }
    }
}

fn fail(e: impl std::fmt::Display) -> i32 {
    eprintln!("error: {e}");
    2
}
