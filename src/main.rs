mod cli;
mod exec;
mod init;
mod model;
mod plan;
mod validate;
mod workspace;

fn main() {
    std::process::exit(cli::run());
}
