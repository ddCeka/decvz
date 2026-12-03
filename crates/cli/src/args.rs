use std::{ffi::OsString, path::PathBuf};

#[derive(Debug, PartialEq, Eq)]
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

#[cfg(test)]
mod tests {
    use super::*;

    fn os_args(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    #[test]
    fn parse_help_and_version_flags() {
        assert_eq!(Args::parse(os_args(&["decvz", "-h"])), Ok(Args::Help));
        assert_eq!(Args::parse(os_args(&["decvz", "--help"])), Ok(Args::Help));
        assert_eq!(Args::parse(os_args(&["decvz", "-V"])), Ok(Args::Version));
        assert_eq!(
            Args::parse(os_args(&["decvz", "--version"])),
            Ok(Args::Version)
        );
    }

    #[test]
    fn parse_game_dir() {
        assert_eq!(
            Args::parse(os_args(&["decvz", "./my_game"])),
            Ok(Args::Decrypt {
                game_dir: PathBuf::from("./my_game"),
            })
        );
    }

    #[test]
    fn reject_missing_unknown_or_extra_arguments() {
        assert!(Args::parse(os_args(&["decvz"])).is_err());
        assert!(
            Args::parse(os_args(&["decvz", "--unknown"]))
                .unwrap_err()
                .contains("unknown option")
        );
        assert!(
            Args::parse(os_args(&["decvz", "dir1", "dir2"]))
                .unwrap_err()
                .contains("unexpected argument")
        );
    }

    #[cfg(unix)]
    #[test]
    fn parse_non_utf8_os_string_path() {
        use std::os::unix::ffi::OsStringExt;

        let bad_utf8 = OsString::from_vec(vec![b'g', b'a', b'm', b'e', 0xff]);
        let parsed = Args::parse(vec![OsString::from("decvz"), bad_utf8.clone()]).unwrap();
        assert_eq!(
            parsed,
            Args::Decrypt {
                game_dir: PathBuf::from(bad_utf8),
            }
        );
    }
}
