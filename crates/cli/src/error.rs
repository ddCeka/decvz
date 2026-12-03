use std::fmt;

use libdecvz::{
    DecryptGameError, InvalidEncryptedBytesError, ParseEncryptionKeyError, ParseSystemJsonError,
};

pub struct DisplayError<'a>(pub &'a DecryptGameError);

impl fmt::Display for DisplayError<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            DecryptGameError::PathNotExists(path) => {
                write!(f, "specified path does not exist: {}", path.display())
            }
            DecryptGameError::PathIsNotADirectory(path) => {
                write!(f, "specified path is not a directory: {}", path.display())
            }
            DecryptGameError::SystemJsonNotFound => {
                write!(f, "System.json was not found")
            }
            DecryptGameError::ReadSystemJson { path, source } => {
                write!(
                    f,
                    "failed to read System.json ({}): {source}",
                    path.display()
                )
            }
            DecryptGameError::ParseSystemJson { path, source } => {
                write!(f, "failed to parse System.json ({}): ", path.display())?;
                write_parse_system_json(f, source)
            }
            DecryptGameError::ScanDirectory(err) => match err.path() {
                Some(path) => write!(f, "failed to scan {}: {err}", path.display()),
                None => write!(f, "failed to scan directory: {err}"),
            },
            DecryptGameError::DuplicateDestination {
                destination,
                first_source,
                second_source,
            } => write!(
                f,
                "multiple encrypted files map to {}: {} and {}",
                destination.display(),
                first_source.display(),
                second_source.display()
            ),
            DecryptGameError::ReadEncryptedFile { path, source } => {
                write!(
                    f,
                    "failed to read encrypted file ({}): {source}",
                    path.display()
                )
            }
            DecryptGameError::InvalidEncryptedFile { path, source } => {
                write!(f, "failed to decrypt file ({}): ", path.display())?;
                write_invalid_encrypted(f, source)
            }
            DecryptGameError::WriteDecryptedFile { path, source } => {
                write!(
                    f,
                    "failed to write decrypted file ({}): {source}",
                    path.display()
                )
            }
            DecryptGameError::RemoveEncryptedFile { path, source } => {
                write!(
                    f,
                    "failed to remove encrypted file ({}): {source}",
                    path.display()
                )
            }
            DecryptGameError::MarkSystemJsonAsUnencrypted { path, source } => {
                write!(
                    f,
                    "failed to mark System.json as unencrypted ({}): {source}",
                    path.display()
                )
            }
        }
    }
}

fn write_parse_system_json(f: &mut fmt::Formatter<'_>, err: &ParseSystemJsonError) -> fmt::Result {
    match err {
        ParseSystemJsonError::InvalidJson(source) => write!(f, "invalid JSON: {source}"),
        ParseSystemJsonError::NotAnObject => write!(f, "content is not a JSON object"),
        ParseSystemJsonError::EncryptionKeyNotExists => write!(f, "encryptionKey does not exist"),
        ParseSystemJsonError::EncryptionKeyIsNotAString => {
            write!(f, "encryptionKey is not a string")
        }
        ParseSystemJsonError::InvalidEncryptionKey {
            encryption_key,
            source,
        } => {
            write!(f, "encryptionKey is invalid ({encryption_key}): ")?;
            write_parse_key(f, source)
        }
    }
}

fn write_parse_key(f: &mut fmt::Formatter<'_>, err: &ParseEncryptionKeyError) -> fmt::Result {
    match err {
        ParseEncryptionKeyError::InvalidCharacter { c, index } => {
            write!(f, "invalid character '{c}' at position {}", index + 1)
        }
        ParseEncryptionKeyError::InvalidLength => {
            write!(f, "invalid length (expected 32 hex characters)")
        }
    }
}

fn write_invalid_encrypted(
    f: &mut fmt::Formatter<'_>,
    err: &InvalidEncryptedBytesError,
) -> fmt::Result {
    match err {
        InvalidEncryptedBytesError::InvalidEncryptionHeader => {
            write!(f, "invalid encryption header")
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn format_path_and_nested_errors() {
        let missing = DecryptGameError::PathNotExists(PathBuf::from("/tmp/missing_game"));
        assert_eq!(
            DisplayError(&missing).to_string(),
            "specified path does not exist: /tmp/missing_game"
        );

        let parse_err = "not_hex".parse::<libdecvz::EncryptionKey>().unwrap_err();
        let sys_err = DecryptGameError::ParseSystemJson {
            path: PathBuf::from("data/System.json"),
            source: ParseSystemJsonError::InvalidEncryptionKey {
                encryption_key: "not_hex".to_owned(),
                source: parse_err,
            },
        };
        let rendered = DisplayError(&sys_err).to_string();
        assert!(rendered.contains("failed to parse System.json (data/System.json)"));
        assert!(rendered.contains("invalid character 'n' at position 1"));
    }
}
