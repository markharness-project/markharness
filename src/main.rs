mod apply;
mod check;
mod cli;
mod exec;
mod expand;
mod fingerprint;
mod init;
mod judge;
mod model;
mod plan;
mod review;
mod strictdoc;
mod validate;
mod workspace;

fn main() {
    std::process::exit(cli::run().code());
}
