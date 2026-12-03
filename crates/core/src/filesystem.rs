mod plan;
mod system_json;

use std::{
    collections::HashMap,
    fs, io,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use rayon::prelude::*;
use thiserror::Error;
use walkdir::WalkDir;

use crate::{Encrypted, encrypted, encryption_key::EncryptionKey, system_json as mem_system_json};

use {plan::Plan, system_json::SystemJson};

pub fn decrypt(game_dir: &Path) -> Result<(), DecryptionError> {
    let mut system_json = SystemJson::new(game_dir)?;

    let entries = WalkDir::new(game_dir)
        .into_iter()
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| DecryptionError::ScanDirectory {
            path: e.path().map(Path::to_path_buf),
            source: e
                .into_io_error()
                .expect("success since loops won't occur because of follow_links=false"),
         })?;

     let plans: Vec<_> = entries
         .into_iter()
         .filter_map(Plan::new)
         .collect();

     let mut destinations = HashMap::with_capacity(plans.len());
     for plan in &plans {
         if let Some(first_source) =
             destinations.insert(plan.dest.clone(), plan.source.clone())
         {
             return Err(DecryptionError::DuplicateDestination {
                 destination: plan.dest.clone(),
                 first_source,
                 second_source: plan.source.clone(),
             });
         }
     }

     plans
         .into_par_iter()
         .try_for_each(|plan| do_decrypt(&plan, system_json.get_encryption_key()))?;

    system_json.save_as_unencrypted()?;

    Ok(())
}

fn do_decrypt(plan: &Plan, encryption_key: &EncryptionKey) -> Result<(), DecryptionError> {
    let bytes = fs::read(&plan.source) //
        .map_err(|source| DecryptionError::ReadEncryptedFile {
            path: plan.source.clone(),
            source,
        })?;

    let encrypted = Encrypted::new(bytes) //
        .map_err(|source| DecryptionError::InvalidEncryptedFile {
            path: plan.source.clone(),
            source,
        })?;

    let decrypted_view = encrypted.into_decrypted_view(encryption_key);

    let (temp, mut file) = loop {
         let sequence = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
         let mut temp = plan.dest.as_os_str().to_os_string();
         temp.push(format!(".decvz-{}-{sequence}.tmp", std::process::id()));
         let temp = PathBuf::from(temp);

         match fs::OpenOptions::new()
             .write(true)
             .create_new(true)
             .open(&temp)
         {
             Ok(file) => break (temp, file),
             Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
             Err(source) => {
                 return Err(DecryptionError::WriteDecryptedFile {
                     path: plan.source.clone(),
                     source,
                 });
             }
         }
     };

     if let Err(source) = file.write_all(decrypted_view.as_bytes()) {
         drop(file);
         let _ = fs::remove_file(&temp);
         return Err(DecryptionError::WriteDecryptedFile {
             path: plan.source.clone(),
             source,
         });
     }
     drop(file);

     if let Err(source) = fs::rename(&temp, &plan.dest) {
         let _ = fs::remove_file(&temp);
         return Err(DecryptionError::WriteDecryptedFile {
             path: plan.source.clone(),
             source,
         });
     }

    fs::remove_file(&plan.source) //
        .map_err(|source| DecryptionError::RemoveEncryptedFile {
            path: plan.source.clone(),
            source,
        })
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Error)]
pub enum DecryptionError {
    #[error("{0} not exists")]
    PathNotExists(PathBuf),

    #[error("{0} is not a directory")]
    PathIsNotADirectory(PathBuf),

    #[error("System.json not found")]
    SystemJsonNotFound,

    #[error("failed to read System.json({path})")]
    ReadSystemJson {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed to parse System.json({path})")]
    ParseSystemJson {
        path: PathBuf,
        #[source]
        source: mem_system_json::ParseError,
    },

    #[error("failed to scan({path:?})")]
    ScanDirectory {
        path: Option<PathBuf>,
        #[source]
        source: io::Error,
    },

     #[error(
         "multiple encrypted files map to {destination}: {first_source} and {second_source}"
     )]
     DuplicateDestination {
         destination: PathBuf,
         first_source: PathBuf,
         second_source: PathBuf,
     },

    #[error("failed to read encrypted file({path})")]
    ReadEncryptedFile {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed to decrypt file({path})")]
    InvalidEncryptedFile {
        path: PathBuf,
        #[source]
        source: encrypted::InvalidEncryptedBytesError,
    },

    #[error("failed to write decrypted file({path})")]
    WriteDecryptedFile {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed to remove encrypted file({path})")]
    RemoveEncryptedFile {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed to mark System.json as unencrypted({path})")]
    MarkSystemJsonAsUnencrypted {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

impl From<system_json::NewError> for DecryptionError {
    fn from(value: system_json::NewError) -> Self {
        match value {
            system_json::NewError::PathNotExists(path_buf) => {
                DecryptionError::PathNotExists(path_buf)
            }
            system_json::NewError::PathIsNotADirectory(path_buf) => {
                DecryptionError::PathIsNotADirectory(path_buf)
            }
            system_json::NewError::SystemJsonNotFound => DecryptionError::SystemJsonNotFound,
            system_json::NewError::ReadSystemJson { path, source } => {
                DecryptionError::ReadSystemJson { path, source }
            }
            system_json::NewError::ParseSystemJson { path, source } => {
                DecryptionError::ParseSystemJson { path, source }
            }
        }
    }
}

impl From<system_json::SaveError> for DecryptionError {
    fn from(value: system_json::SaveError) -> Self {
        match value {
            system_json::SaveError::Io { path, source } => {
                DecryptionError::MarkSystemJsonAsUnencrypted { path, source }
            }
        }
    }
}
