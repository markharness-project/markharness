use clap::{Parser, Subcommand};

use crate::{exec, init, validate, workspace};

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
    /// Read the .markharness/ directory and report structure errors
    Status,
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
        Command::Status => status(&root),
    }
}

fn status(root: &std::path::Path) -> i32 {
    let mut ws = match workspace::load(root) {
        Ok(ws) => ws,
        Err(e) => return fail(e),
    };
    let cross_file = validate::validate(&ws);
    ws.errors.extend(cross_file);
    if ws.errors.is_empty() {
        println!(
            "{} requirements, {} features",
            ws.requirements.len(),
            ws.features.len()
        );
        return 0;
    }
    for e in &ws.errors {
        eprintln!("structure error: {e}");
    }
    1
}

fn fail(e: impl std::fmt::Display) -> i32 {
    eprintln!("error: {e}");
    2
}
