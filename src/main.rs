mod apply;
mod bind;
mod build;
mod check;
mod cli;
mod exec;
mod expand;
mod fingerprint;
mod git;
mod gui;
mod init;
mod judge;
mod model;
mod plan;
mod review;
mod status_json;
mod strictdoc;
mod validate;
mod workspace;

fn main() {
    std::process::exit(cli::run().code());
}
