use std::{ops::Deref, str::FromStr};

use hex::FromHexError;
use thiserror::Error;

const ENCRYPTION_HEADER: [u8; 16] = *b"RPGMV\0\0\0\0\x03\x01\0\0\0\0\0";
const KEY_LEN: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncryptionKey([u8; KEY_LEN]);

impl FromStr for EncryptionKey {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut bytes = [0u8; KEY_LEN];
        hex::decode_to_slice(s, &mut bytes)?;
        Ok(Self(bytes))
    }
}

impl EncryptionKey {
    pub fn as_bytes(&self) -> &[u8; KEY_LEN] {
        &self.0
    }

    pub fn iter(&self) -> impl Iterator<Item = u8> + '_ {
        self.0.iter().copied()
    }
}

#[derive(Debug, Error)]
pub enum ParseError {
    #[error("invalid character at index {index}: {c:?}")]
    InvalidCharacter { c: char, index: usize },

    #[error("invalid key length: expected {KEY_LEN} bytes (32 hex characters)")]
    InvalidLength,
}

impl From<FromHexError> for ParseError {
    fn from(e: FromHexError) -> Self {
        match e {
            FromHexError::InvalidHexCharacter { c, index } => Self::InvalidCharacter { c, index },
            FromHexError::OddLength | FromHexError::InvalidStringLength => Self::InvalidLength,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Encrypted(Vec<u8>);

impl Encrypted {
    pub fn new(bytes: Vec<u8>) -> Result<Self, InvalidEncryptedBytesError> {
        if !bytes.starts_with(&ENCRYPTION_HEADER) {
            return Err(InvalidEncryptedBytesError::InvalidEncryptionHeader);
        }

        Ok(Self(bytes))
    }

    pub fn into_decrypted_view(mut self, encryption_key: &EncryptionKey) -> DecryptedView {
        let body = &mut self.0[ENCRYPTION_HEADER.len()..];
        for (byte, mask) in body.iter_mut().zip(encryption_key.iter()) {
            *byte ^= mask;
        }
        DecryptedView(self.0)
    }
}

#[derive(Debug, Error)]
pub enum InvalidEncryptedBytesError {
    #[error("invalid encryption header")]
    InvalidEncryptionHeader,
}

#[derive(Debug, Clone)]
pub struct DecryptedView(Vec<u8>);

impl DecryptedView {
    pub fn as_bytes(&self) -> &[u8] {
        &self.0[ENCRYPTION_HEADER.len()..]
    }

    pub fn into_vec(mut self) -> Vec<u8> {
        self.0.drain(..ENCRYPTION_HEADER.len());
        self.0
    }
}

impl AsRef<[u8]> for DecryptedView {
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl Deref for DecryptedView {
    type Target = [u8];

    fn deref(&self) -> &Self::Target {
        self.as_bytes()
    }
}
