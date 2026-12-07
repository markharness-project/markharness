mod apply;
mod cli;
mod exec;
mod init;
mod judge;
mod model;
mod plan;
mod strictdoc;
mod validate;
mod workspace;

fn main() {
    std::process::exit(cli::run().code());
}
