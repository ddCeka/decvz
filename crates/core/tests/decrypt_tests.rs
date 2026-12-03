use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use libdecvz::{
    DecryptGameError, Encrypted, EncryptionKey, InvalidEncryptedBytesError,
    ParseEncryptionKeyError, ParseSystemJsonError, SystemJson, decrypt_game,
};

const SAMPLE_KEY_HEX: &str = "00112233445566778899aabbccddeeff";
const HEADER: &[u8; 16] = b"RPGMV\0\0\0\0\x03\x01\0\0\0\0\0";

static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "libdecvz-test-{}-{}-{id}",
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

#[test]
fn parse_encryption_key_valid_and_invalid() {
    let key: EncryptionKey = SAMPLE_KEY_HEX.parse().expect("valid 32-char hex key");
    assert_eq!(key.as_bytes()[0], 0x00);
    assert_eq!(key.as_bytes()[15], 0xff);

    let short_err = "0011".parse::<EncryptionKey>().unwrap_err();
    assert!(matches!(short_err, ParseEncryptionKeyError::InvalidLength));

    let long_err = "00112233445566778899aabbccddeeff00"
        .parse::<EncryptionKey>()
        .unwrap_err();
    assert!(matches!(long_err, ParseEncryptionKeyError::InvalidLength));

    let bad_char_err = "00112233445566778899aabbccddeezz"
        .parse::<EncryptionKey>()
        .unwrap_err();
    assert!(matches!(
        bad_char_err,
        ParseEncryptionKeyError::InvalidCharacter { c: 'z', index: 30 }
    ));
}

#[test]
fn encrypted_roundtrip_and_invalid_header() {
    let key: EncryptionKey = SAMPLE_KEY_HEX.parse().unwrap();
    let original = b"PNG_FAKE_PAYLOAD_WITH_MORE_THAN_16_BYTES_TO_VERIFY_TAIL";
    let cipher = encrypt_bytes(original, &key);

    let encrypted = Encrypted::new(cipher).expect("valid RPGMV header");
    let view = encrypted.into_decrypted_view(&key);
    assert_eq!(view.as_bytes(), original);
    assert_eq!(&*view, original);
    assert_eq!(view.into_vec(), original);

    let bad = Encrypted::new(b"NOT_RPGMV_HEADER_1234567890".to_vec()).unwrap_err();
    assert!(matches!(
        bad,
        InvalidEncryptedBytesError::InvalidEncryptionHeader
    ));
}

#[test]
fn system_json_parses_bom_and_marks_unencrypted() {
    let raw_with_bom = format!(
        "\u{feff}{{\"encryptionKey\": \"{SAMPLE_KEY_HEX}\", \"hasEncryptedAudio\": true, \"hasEncryptedImages\": true, \"gameTitle\": \"Test\"}}"
    );

    let mut sys: SystemJson = raw_with_bom.parse().expect("parse System.json with BOM");
    assert_eq!(
        sys.encryption_key(),
        &SAMPLE_KEY_HEX.parse::<EncryptionKey>().unwrap()
    );

    sys.mark_as_unencrypted();
    let serialized = sys.to_string();
    assert!(serialized.contains("\"hasEncryptedAudio\":false"));
    assert!(serialized.contains("\"hasEncryptedImages\":false"));
    assert!(serialized.contains("\"gameTitle\":\"Test\""));

    let missing_key = "{}".parse::<SystemJson>().unwrap_err();
    assert!(matches!(
        missing_key,
        ParseSystemJsonError::EncryptionKeyNotExists
    ));

    let not_obj = "[]".parse::<SystemJson>().unwrap_err();
    assert!(matches!(not_obj, ParseSystemJsonError::NotAnObject));
}

#[test]
fn decrypt_game_mv_directory_end_to_end() {
    let temp = TempDir::new("mv-game");
    let www = temp.path().join("www");
    let data = www.join("data");
    let img = www.join("img").join("pictures");
    let audio = www.join("audio").join("bgm");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&img).unwrap();
    fs::create_dir_all(&audio).unwrap();

    fs::write(
        data.join("System.json"),
        format!(
            "{{\"encryptionKey\":\"{SAMPLE_KEY_HEX}\",\"hasEncryptedAudio\":true,\"hasEncryptedImages\":true}}"
        ),
    )
    .unwrap();

    let key: EncryptionKey = SAMPLE_KEY_HEX.parse().unwrap();
    let png_plain = b"\x89PNG\r\n\x1a\nfake_png_content_123456";
    let ogg_plain = b"OggS\x00\x02fake_ogg_content_123456";

    let enc_png = img.join("Actor1.RPGMVP");
    let enc_ogg = audio.join("Theme.ogg_");
    fs::write(&enc_png, encrypt_bytes(png_plain, &key)).unwrap();
    fs::write(&enc_ogg, encrypt_bytes(ogg_plain, &key)).unwrap();

    decrypt_game(temp.path()).expect("decrypt MV game");

    assert!(!enc_png.exists());
    assert!(!enc_ogg.exists());
    assert_eq!(fs::read(img.join("Actor1.png")).unwrap(), png_plain);
    assert_eq!(fs::read(audio.join("Theme.ogg")).unwrap(), ogg_plain);

    let updated_sys = fs::read_to_string(data.join("System.json")).unwrap();
    assert!(updated_sys.contains("\"hasEncryptedAudio\":false"));
    assert!(updated_sys.contains("\"hasEncryptedImages\":false"));
}

#[test]
fn decrypt_game_rejects_duplicate_destinations() {
    let temp = TempDir::new("dup-dest");
    let data = temp.path().join("data");
    let img = temp.path().join("img");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&img).unwrap();

    fs::write(
        data.join("System.json"),
        format!("{{\"encryptionKey\":\"{SAMPLE_KEY_HEX}\"}}"),
    )
    .unwrap();

    let key: EncryptionKey = SAMPLE_KEY_HEX.parse().unwrap();
    let file_a = img.join("Hero.rpgmvp");
    let file_b = img.join("Hero.png_");
    fs::write(&file_a, encrypt_bytes(b"a", &key)).unwrap();
    fs::write(&file_b, encrypt_bytes(b"b", &key)).unwrap();

    let err = decrypt_game(temp.path()).unwrap_err();
    assert!(matches!(err, DecryptGameError::DuplicateDestination { .. }));
    assert!(file_a.exists());
    assert!(file_b.exists());
}
