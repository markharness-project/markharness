use clap::{Parser, Subcommand};

use crate::{exec, init};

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
    match cli.command {
        Command::Init => {
            let root = match std::env::current_dir() {
                Ok(p) => p,
                Err(e) => return fail(format!("cannot determine the current directory: {e}")),
            };
            match exec::execute(&init::plan(&root)) {
                Ok(()) => 0,
                Err(e) => fail(e),
            }
        }
    }
}

fn fail(e: impl std::fmt::Display) -> i32 {
    eprintln!("error: {e}");
    2
}
