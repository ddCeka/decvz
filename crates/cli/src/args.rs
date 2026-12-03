use std::{env, path::PathBuf};

pub enum Args {
    Decrypt { game_dir: PathBuf },
    Help,
    Version,
}

impl Args {
    pub fn parse(mut args: env::Args) -> Result<Self, String> {
        args.next();

        match args.next() {
            Some(arg) if arg == "-h" || arg == "--help" => Ok(Self::Help),
            Some(arg) if arg == "-V" || arg == "--version" => Ok(Self::Version),
            Some(arg) => {
                if let Some(extra) = args.next() {
                    return Err(format!("unexpected argument: {extra}"));
                }

                Ok(Self::Decrypt {
                    game_dir: PathBuf::from(arg),
                })
            }
            None => Err("Usage: decvz [OPTIONS] <game_dir>".to_owned()),
        }
    }
}

impl Args {
    pub fn print_help() {
        println!(
            "Usage: decvz [OPTIONS] <game_dir>

Decrypt encrypted assets in an RPG Maker MV/MZ game.

Arguments:
  <game_dir>  Game directory or its www directory

Options:
  -h, --help     Print help
  -V, --version  Print version"
        );
    }
}
