#[path = "../src/args.rs"]
mod args;

#[path = "../src/error.rs"]
mod error;

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

use args::Args;
use error::DisplayError;
use libdecvz::{DecryptGameError, EncryptionKey};

const SAMPLE_KEY_HEX: &str = "00112233445566778899aabbccddeeff";
const HEADER: &[u8; 16] = b"RPGMV\0\0\0\0\x03\x01\0\0\0\0\0";

static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "decvz-cli-test-{}-{}-{id}",
            prefix,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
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

fn encrypt_bytes(plain: &[u8], key: &EncryptionKey) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER.len() + plain.len());
    out.extend_from_slice(HEADER);
    out.extend_from_slice(plain);
    for (byte, mask) in out[HEADER.len()..].iter_mut().zip(key.iter()) {
        *byte ^= mask;
    }
    out
}

fn os_args(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
}

#[test]
fn args_parse_flags_and_paths() {
    assert!(matches!(
        Args::parse(os_args(&["decvz", "-h"])),
        Ok(Args::Help)
    ));
    assert!(matches!(
        Args::parse(os_args(&["decvz", "--help"])),
        Ok(Args::Help)
    ));
    assert!(matches!(
        Args::parse(os_args(&["decvz", "-V"])),
        Ok(Args::Version)
    ));
    assert!(matches!(
        Args::parse(os_args(&["decvz", "--version"])),
        Ok(Args::Version)
    ));

    match Args::parse(os_args(&["decvz", "/tmp/my_game"])) {
        Ok(Args::Decrypt { game_dir }) => assert_eq!(game_dir, PathBuf::from("/tmp/my_game")),
        _ => panic!("expected Decrypt variant"),
    }

    assert!(Args::parse(os_args(&["decvz"])).is_err());
    assert!(Args::parse(os_args(&["decvz", "--unknown"])).is_err());
    assert!(Args::parse(os_args(&["decvz", "a", "b"])).is_err());
}

#[cfg(unix)]
#[test]
fn args_parse_non_utf8_os_string() {
    use std::os::unix::ffi::OsStringExt;

    let raw_path = OsString::from_vec(vec![0xff, 0xfe, b'g', b'a', b'm', b'e']);
    let input = vec![OsString::from("decvz"), raw_path.clone()];

    match Args::parse(input) {
        Ok(Args::Decrypt { game_dir }) => assert_eq!(game_dir.into_os_string(), raw_path),
        _ => panic!("expected Decrypt with non-UTF-8 OsString"),
    }
}

#[test]
fn display_error_formats_human_readable_messages() {
    let err = DecryptGameError::PathNotExists(PathBuf::from("/no/such/dir"));
    let formatted = DisplayError(&err).to_string();
    assert!(formatted.contains("specified path does not exist"));
    assert!(formatted.contains("/no/such/dir"));

    let missing_sys = DecryptGameError::SystemJsonNotFound;
    assert_eq!(
        DisplayError(&missing_sys).to_string(),
        "System.json was not found"
    );
}

#[test]
fn cli_binary_help_version_and_decrypt_end_to_end() {
    let bin = env!("CARGO_BIN_EXE_decvz");

    let help_out = Command::new(bin)
        .arg("--help")
        .output()
        .expect("run --help");
    assert!(help_out.status.success());
    let stdout = String::from_utf8_lossy(&help_out.stdout);
    assert!(stdout.contains("Usage: decvz [OPTIONS] <game_dir>"));

    let ver_out = Command::new(bin)
        .arg("--version")
        .output()
        .expect("run --version");
    assert!(ver_out.status.success());
    let ver_stdout = String::from_utf8_lossy(&ver_out.stdout);
    assert!(ver_stdout.starts_with("decvz "));

    let fail_out = Command::new(bin)
        .arg("/definitely/missing/game/dir")
        .output()
        .expect("run missing dir");
    assert!(!fail_out.status.success());
    let stderr = String::from_utf8_lossy(&fail_out.stderr);
    assert!(stderr.contains("specified path does not exist"));

    let temp = TempDir::new("e2e-mz");
    let data = temp.path().join("data");
    let img = temp.path().join("img");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&img).unwrap();

    fs::write(
        data.join("System.json"),
        format!(
            "{{\"encryptionKey\":\"{SAMPLE_KEY_HEX}\",\"hasEncryptedAudio\":true,\"hasEncryptedImages\":true}}"
        ),
    )
    .unwrap();

    let key: EncryptionKey = SAMPLE_KEY_HEX.parse().unwrap();
    let original_png = b"\x89PNG\r\n\x1a\ncli_test_payload_123456";
    let enc_file = img.join("Title.rpgmvp");
    fs::write(&enc_file, encrypt_bytes(original_png, &key)).unwrap();

    let run_out = Command::new(bin)
        .arg(temp.path())
        .output()
        .expect("run decvz decrypt");
    assert!(
        run_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&run_out.stderr)
    );

    assert!(!enc_file.exists());
    assert_eq!(fs::read(img.join("Title.png")).unwrap(), original_png);
}
