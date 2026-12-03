use std::{ffi::OsString, path::PathBuf};

pub enum Args {
    Decrypt { game_dir: PathBuf },
    Help,
    Version,
}

impl Args {
    pub fn parse<I>(args: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = OsString>,
    {
        let mut iter = args.into_iter().skip(1);

        let Some(first) = iter.next() else {
            return Err("Usage: decvz [OPTIONS] <game_dir>".to_owned());
        };

        if first == "-h" || first == "--help" {
            return Ok(Self::Help);
        }
        if first == "-V" || first == "--version" {
            return Ok(Self::Version);
        }

        if let Some(flag) = first.to_str().filter(|s| s.starts_with('-')) {
            return Err(format!("unknown option: {flag}"));
        }

        if let Some(extra) = iter.next() {
            return Err(format!("unexpected argument: {}", extra.to_string_lossy()));
        }

        Ok(Self::Decrypt {
            game_dir: PathBuf::from(first),
        })
    }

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
