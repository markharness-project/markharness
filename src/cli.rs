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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Ok,
    Findings,
    InvalidInput,
}

impl Exit {
    pub fn code(self) -> i32 {
        match self {
            Exit::Ok => 0,
            Exit::Findings => 1,
            Exit::InvalidInput => 2,
        }
    }
}

pub fn run() -> Exit {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => {
            let _ = e.print();
            return if e.use_stderr() {
                Exit::InvalidInput
            } else {
                Exit::Ok
            };
        }
    };
    let root = match std::env::current_dir() {
        Ok(p) => p,
        Err(e) => return fail(format!("cannot determine the current directory: {e}")),
    };
    match cli.command {
        Command::Init => match exec::execute(&init::plan(&root)) {
            Ok(()) => Exit::Ok,
            Err(e) => fail(e),
        },
        Command::Status { fail_on } => status(&root, &fail_on),
    }
}

enum StateName {
    Judged(State),
    NotYetAvailable,
    Informational,
}

const STATE_NAMES: [(&str, StateName); 7] = [
    ("dangling", StateName::Judged(State::Dangling)),
    ("unsatisfied", StateName::Judged(State::Unsatisfied)),
    ("unreviewed", StateName::NotYetAvailable),
    ("suspect", StateName::NotYetAvailable),
    ("unguaranteed", StateName::NotYetAvailable),
    ("binding_stale", StateName::NotYetAvailable),
    ("accepted_with_unknowns", StateName::Informational),
];

fn parse_state(s: &str) -> Result<State, String> {
    let reason = match STATE_NAMES.iter().find(|(name, _)| *name == s) {
        Some((_, StateName::Judged(state))) => return Ok(*state),
        Some((_, StateName::NotYetAvailable)) => "is not available in this version",
        Some((_, StateName::Informational)) => "is informational and cannot be used",
        None => "is not a state name",
    };
    let names: Vec<&str> = STATE_NAMES
        .iter()
        .filter(|(_, kind)| matches!(kind, StateName::Judged(_)))
        .map(|(name, _)| *name)
        .collect();
    Err(format!(
        "{s:?} {reason}; expected one of: {}",
        names.join(", ")
    ))
}

fn status(root: &std::path::Path, fail_on: &[State]) -> Exit {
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
        return Exit::Findings;
    }
    let report = judge::judge(&ws);
    print_report(&report);
    if fail_on.iter().any(|s| report.present().contains(s)) {
        Exit::Findings
    } else {
        Exit::Ok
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

fn fail(e: impl std::fmt::Display) -> Exit {
    eprintln!("error: {e}");
    Exit::InvalidInput
}
