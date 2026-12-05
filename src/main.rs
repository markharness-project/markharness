mod cli;
mod exec;
mod init;
mod plan;

fn main() {
    std::process::exit(cli::run());
}
