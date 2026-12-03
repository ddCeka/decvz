use std::{env, process};

use libdecvz::decrypt_game;

use decvz_cli::{Args, AsDisplay};

fn main() {
    let args = Args::parse(env::args()).unwrap_or_else(|e| {
        eprintln!("{e}");
        process::exit(1);
    });

    match args {
        Args::Help => Args::print_help(),
        Args::Version => println!("decvz {}", env!("CARGO_PKG_VERSION")),
        Args::Decrypt { game_dir } => {
            if let Err(e) = decrypt_game(&game_dir) {
                eprintln!("{}", e.as_display());
                process::exit(1);
            }
        }
    }
}
