use std::{fmt, str::FromStr};

use serde_json::{Map, Value};
use thiserror::Error;

use crate::crypto::{self, EncryptionKey};

#[derive(Debug, Clone)]
pub struct SystemJson {
    encryption_key: EncryptionKey,
    content: Map<String, Value>,
}

impl FromStr for SystemJson {
    type Err = ParseError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        let trimmed = raw.strip_prefix('\u{feff}').unwrap_or(raw);

        let value: Value = serde_json::from_str(trimmed)?;
        let Value::Object(content) = value else {
            return Err(ParseError::NotAnObject);
        };

        let Some(encryption_key) = content.get("encryptionKey") else {
            return Err(ParseError::EncryptionKeyNotExists);
        };
        let Value::String(encryption_key) = encryption_key else {
            return Err(ParseError::EncryptionKeyIsNotAString);
        };

        let encryption_key =
            encryption_key
                .parse()
                .map_err(|source| ParseError::InvalidEncryptionKey {
                    encryption_key: encryption_key.clone(),
                    source,
                })?;

        Ok(Self {
            encryption_key,
            content,
        })
    }
}

impl fmt::Display for SystemJson {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let serialized = serde_json::to_string(&self.content).map_err(|_| fmt::Error)?;
        f.write_str(&serialized)
    }
}

impl SystemJson {
    pub fn mark_as_unencrypted(&mut self) {
        self.content.insert("hasEncryptedAudio".into(), Value::Bool(false));
        self.content.insert("hasEncryptedImages".into(), Value::Bool(false));
    }

    pub fn encryption_key(&self) -> &EncryptionKey {
        &self.encryption_key
    }
}

#[cfg(feature = "filesystem")]
impl SystemJson {
    pub(crate) fn load_from_game_dir(
        game_dir: &std::path::Path,
    ) -> Result<(std::path::PathBuf, Self), crate::game::DecryptGameError> {
        use std::fs;
        use crate::game::DecryptGameError;

        if !game_dir.exists() {
            return Err(DecryptGameError::PathNotExists(game_dir.to_path_buf()));
        }
        if !game_dir.is_dir() {
            return Err(DecryptGameError::PathIsNotADirectory(game_dir.to_path_buf()));
        }

        let mv_path = game_dir.join("www").join("data").join("System.json");
        let mz_path = game_dir.join("data").join("System.json");

        let path = [mv_path, mz_path]
            .into_iter()
            .find(|p| p.is_file())
            .ok_or(DecryptGameError::SystemJsonNotFound)?;

        let content = fs::read_to_string(&path).map_err(|source| DecryptGameError::ReadSystemJson {
            path: path.clone(),
            source,
        })?;

        let parsed = content
            .parse::<Self>()
            .map_err(|source| DecryptGameError::ParseSystemJson {
                path: path.clone(),
                source,
            })?;

        Ok((path, parsed))
    }

    pub(crate) fn save_unencrypted_to(
        &mut self,
        path: &std::path::Path,
    ) -> Result<(), crate::game::DecryptGameError> {
        self.mark_as_unencrypted();
        crate::game::write_atomic(path, self.to_string().as_bytes()).map_err(|source| {
            crate::game::DecryptGameError::MarkSystemJsonAsUnencrypted {
                path: path.to_path_buf(),
                source,
            }
        })
    }
}

#[derive(Debug, Error)]
pub enum ParseError {
    #[error("invalid JSON: {0}")]
    InvalidJson(#[from] serde_json::Error),

    #[error("System.json root value is not a JSON object")]
    NotAnObject,

    #[error("encryptionKey does not exist")]
    EncryptionKeyNotExists,

    #[error("encryptionKey is not a string")]
    EncryptionKeyIsNotAString,

    #[error("invalid encryptionKey ({encryption_key})")]
    InvalidEncryptionKey {
        encryption_key: String,
        #[source]
        source: crypto::ParseError,
    },
}
