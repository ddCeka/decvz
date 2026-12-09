use std::{
    collections::HashMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use rayon::prelude::*;
use thiserror::Error;
use walkdir::cursor::{Cursor, DirEntry};

use crate::{
    crypto::{Encrypted, EncryptionKey, InvalidEncryptedBytesError},
    system_json::{ParseError as ParseSystemJsonError, SystemJson},
};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn decrypt_game(game_dir: &Path) -> Result<(), DecryptGameError> {
    let (system_json_path, mut system_json) = SystemJson::load_from_game_dir(game_dir)?;

    let mut plans = Vec::new();
    let mut cursor = Cursor::new(game_dir);
    while let Some(result) = cursor.next() {
        let entry = result?;
        if let Some(plan) = Plan::from_dir_entry(entry.dir_entry()) {
            plans.push(plan);
        }
    }

    let mut destinations = HashMap::with_capacity(plans.len());
    for plan in &plans {
        if let Some(first_source) = destinations.insert(plan.dest.clone(), plan.source.clone()) {
            return Err(DecryptGameError::DuplicateDestination {
                destination: plan.dest.clone(),
                first_source,
                second_source: plan.source.clone(),
            });
        }
    }

    plans
        .into_par_iter()
        .try_for_each(|plan| decrypt_file(&plan, system_json.encryption_key()))?;

    system_json.save_unencrypted_to(&system_json_path)?;

    Ok(())
}

struct Plan {
    source: PathBuf,
    dest: PathBuf,
}

impl Plan {
    fn from_dir_entry(entry: &DirEntry) -> Option<Self> {
        if !entry.file_type().is_file() {
            return None;
        }

        let path = entry.path();
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        let target_ext = match ext.as_str() {
            "rpgmvo" | "ogg_" => "ogg",
            "rpgmvm" | "m4a_" => "m4a",
            "rpgmvp" | "png_" => "png",
            _ => return None,
        };

        let source = path.to_path_buf();
        let dest = source.with_extension(target_ext);

        Some(Self { source, dest })
    }
}

fn decrypt_file(plan: &Plan, encryption_key: &EncryptionKey) -> Result<(), DecryptGameError> {
    let bytes = fs::read(&plan.source).map_err(|source| DecryptGameError::ReadEncryptedFile {
        path: plan.source.clone(),
        source,
    })?;

    let encrypted =
        Encrypted::new(bytes).map_err(|source| DecryptGameError::InvalidEncryptedFile {
            path: plan.source.clone(),
            source,
        })?;

    let decrypted_view = encrypted.into_decrypted_view(encryption_key);

    write_atomic(&plan.dest, decrypted_view.as_bytes()).map_err(|source| {
        DecryptGameError::WriteDecryptedFile {
            path: plan.dest.clone(),
            source,
        }
    })?;

    fs::remove_file(&plan.source).map_err(|source| DecryptGameError::RemoveEncryptedFile {
        path: plan.source.clone(),
        source,
    })
}

pub(crate) fn write_atomic(dest: &Path, data: &[u8]) -> io::Result<()> {
    let (temp_path, mut file) = loop {
        let sequence = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut temp = dest.as_os_str().to_os_string();
        temp.push(format!(".decvz-{}-{sequence}.tmp", std::process::id()));
        let temp_path = PathBuf::from(temp);

        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
        {
            Ok(file) => break (temp_path, file),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    };

    let write_result = (|| -> io::Result<()> {
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp_path, dest)?;
        Ok(())
    })();

    if write_result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }

    write_result
}

#[derive(Debug, Error)]
pub enum DecryptGameError {
    #[error("path does not exist: {0:?}")]
    PathNotExists(PathBuf),

    #[error("path is not a directory: {0:?}")]
    PathIsNotADirectory(PathBuf),

    #[error("System.json not found")]
    SystemJsonNotFound,

    #[error("failed to read System.json ({path:?})")]
    ReadSystemJson {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed to parse System.json ({path:?})")]
    ParseSystemJson {
        path: PathBuf,
        #[source]
        source: ParseSystemJsonError,
    },

    #[error("failed to scan directory: {0}")]
    ScanDirectory(#[from] walkdir::Error),

    #[error(
        "multiple encrypted files map to {destination:?}: {first_source:?} and {second_source:?}"
    )]
    DuplicateDestination {
        destination: PathBuf,
        first_source: PathBuf,
        second_source: PathBuf,
    },

    #[error("failed to read encrypted file ({path:?})")]
    ReadEncryptedFile {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed to decrypt file ({path:?})")]
    InvalidEncryptedFile {
        path: PathBuf,
        #[source]
        source: InvalidEncryptedBytesError,
    },

    #[error("failed to write decrypted file ({path:?})")]
    WriteDecryptedFile {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed to remove encrypted file ({path:?})")]
    RemoveEncryptedFile {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed to mark System.json as unencrypted ({path:?})")]
    MarkSystemJsonAsUnencrypted {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}
