use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

const SAMPLE_KEY_HEX: &str = "d41d8cd98f00b204e9800998ecf8427e";
const SAMPLE_KEY_BYTES: [u8; 16] = [
    0xd4, 0x1d, 0x8c, 0xd9, 0x8f, 0x00, 0xb2, 0x04, 0xe9, 0x80, 0x09, 0x98, 0xec, 0xf8, 0x42, 0x7e,
];
const RPGMV_HEADER: [u8; 16] = *b"RPGMV\0\0\0\0\x03\x01\0\0\0\0\0";

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "decvz-cli-test-{prefix}-{}-{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp test dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn encrypt_asset(plain: &[u8], key: &[u8; 16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(RPGMV_HEADER.len() + plain.len());
    out.extend_from_slice(&RPGMV_HEADER);
    for (i, &byte) in plain.iter().enumerate() {
        if i < 16 {
            out.push(byte ^ key[i]);
        } else {
            out.push(byte);
        }
    }
    out
}

#[test]
fn cli_help_and_version_exit_zero() {
    let bin = env!("CARGO_BIN_EXE_decvz");

    let help = Command::new(bin).arg("--help").output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("Usage: decvz"));

    let version = Command::new(bin).arg("--version").output().unwrap();
    assert!(version.status.success());
    assert!(String::from_utf8_lossy(&version.stdout).contains("decvz "));
}

#[test]
fn cli_missing_path_exits_nonzero_with_clean_error() {
    let bin = env!("CARGO_BIN_EXE_decvz");
    let output = Command::new(bin)
        .arg("/nonexistent/path/for/decvz/test")
        .output()
        .unwrap();

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("specified path does not exist"));
}

#[test]
fn cli_end_to_end_decrypts_game_directory() {
    let bin = env!("CARGO_BIN_EXE_decvz");
    let temp = TempDir::new("e2e");

    let data_dir = temp.path().join("data");
    let img_dir = temp.path().join("img").join("pictures");
    fs::create_dir_all(&data_dir).unwrap();
    fs::create_dir_all(&img_dir).unwrap();

    fs::write(
        data_dir.join("System.json"),
        format!(
            r#"{{"encryptionKey":"{SAMPLE_KEY_HEX}","hasEncryptedAudio":true,"hasEncryptedImages":true}}"#
        ),
    )
    .unwrap();

    let original_png = b"\x89PNG\r\n\x1a\nfake_png_payload_12345";
    let enc_path = img_dir.join("Hero.rpgmvp");
    fs::write(&enc_path, encrypt_asset(original_png, &SAMPLE_KEY_BYTES)).unwrap();

    let output = Command::new(bin).arg(temp.path()).output().unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    assert!(!enc_path.exists());
    assert_eq!(fs::read(img_dir.join("Hero.png")).unwrap(), original_png);
}
