mod args;
mod error;

use std::{env, process};

use args::Args;
use error::DisplayError;
use libdecvz::decrypt_game;

fn main() {
    let args = Args::parse(env::args_os()).unwrap_or_else(|err| {
        eprintln!("{err}");
        process::exit(1);
    });

    match args {
        Args::Help => Args::print_help(),
        Args::Version => println!("decvz {}", env!("CARGO_PKG_VERSION")),
        Args::Decrypt { game_dir } => {
            if let Err(err) = decrypt_game(&game_dir) {
                eprintln!("{}", DisplayError(&err));
                process::exit(1);
            }
        }
    }
}
