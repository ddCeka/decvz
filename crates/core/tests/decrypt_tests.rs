use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use libdecvz::{
    DecryptGameError, Encrypted, EncryptionKey, InvalidEncryptedBytesError,
    ParseEncryptionKeyError, ParseSystemJsonError, SystemJson, decrypt_game,
};

static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

const SAMPLE_KEY_HEX: &str = "d41d8cd98f00b204e9800998ecf8427e";
const RPGMV_HEADER: &[u8; 16] = b"RPGMV\0\0\0\0\x03\x01\0\0\0\0\0";

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "libdecvz-test-{prefix}-{}-{id}",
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

fn encrypt_payload(plain: &[u8], key: &EncryptionKey) -> Vec<u8> {
    let mut out = Vec::with_capacity(RPGMV_HEADER.len() + plain.len());
    out.extend_from_slice(RPGMV_HEADER);
    out.extend_from_slice(plain);

    for (byte, mask) in out[RPGMV_HEADER.len()..].iter_mut().zip(key.iter()) {
        *byte ^= mask;
    }
    out
}

#[test]
fn encryption_key_valid_and_invalid_cases() {
    let key: EncryptionKey = SAMPLE_KEY_HEX.parse().expect("valid 32-char hex key");
    assert_eq!(key.as_bytes().len(), 16);

    assert!(matches!(
        "1234".parse::<EncryptionKey>(),
        Err(ParseEncryptionKeyError::InvalidLength)
    ));
    assert!(matches!(
        "d41d8cd98f00b204e9800998ecf8427".parse::<EncryptionKey>(),
        Err(ParseEncryptionKeyError::InvalidLength)
    ));
    assert!(matches!(
        "z41d8cd98f00b204e9800998ecf8427e".parse::<EncryptionKey>(),
        Err(ParseEncryptionKeyError::InvalidCharacter { c: 'z', index: 0 })
    ));
}

#[test]
fn encrypted_round_trip_and_invalid_header() {
    let key: EncryptionKey = SAMPLE_KEY_HEX.parse().unwrap();
    let original = b"\x89PNG\r\n\x1a\nfake-png-body-longer-than-16-bytes";

    let cipher_bytes = encrypt_payload(original, &key);
    let encrypted = Encrypted::new(cipher_bytes).expect("valid RPGMV header");
    let view = encrypted.into_decrypted_view(&key);

    assert_eq!(view.as_bytes(), original);
    assert_eq!(&*view, original);
    assert_eq!(view.into_vec(), original);

    let bad = Encrypted::new(b"NOT_RPGMV_HEADER_DATA".to_vec());
    assert!(matches!(
        bad,
        Err(InvalidEncryptedBytesError::InvalidEncryptionHeader)
    ));
}

#[test]
fn system_json_handles_bom_and_unencrypted_flags() {
    let raw_with_bom = format!(
        "\u{{feff}}{{\"encryptionKey\": \"{SAMPLE_KEY_HEX}\", \"hasEncryptedAudio\": true, \"hasEncryptedImages\": true}}"
    );

    let mut sys: SystemJson = raw_with_bom.parse().expect("parse System.json with BOM");
    assert_eq!(sys.encryption_key().as_bytes().len(), 16);

    sys.mark_as_unencrypted();
    let serialized = sys.to_string();
    assert!(serialized.contains("\"hasEncryptedAudio\":false"));
    assert!(serialized.contains("\"hasEncryptedImages\":false"));

    assert!(matches!(
        "[]".parse::<SystemJson>(),
        Err(ParseSystemJsonError::NotAnObject)
    ));
    assert!(matches!(
        "{}".parse::<SystemJson>(),
        Err(ParseSystemJsonError::EncryptionKeyNotExists)
    ));
    assert!(matches!(
        "{\"encryptionKey\": 123}".parse::<SystemJson>(),
        Err(ParseSystemJsonError::EncryptionKeyIsNotAString)
    ));
}

#[test]
fn decrypt_game_end_to_end_mv_and_mz() {
    let key: EncryptionKey = SAMPLE_KEY_HEX.parse().unwrap();
    let plain_png = b"\x89PNG\r\n\x1a\nhello-world-image-bytes";
    let plain_ogg = b"OggS\x00\x02hello-world-audio-bytes";

    // RPG Maker MZ layout (data/System.json, .png_, .ogg_)
    let mz_dir = TempDir::new("mz");
    let data_dir = mz_dir.path().join("data");
    let img_dir = mz_dir.path().join("img");
    let audio_dir = mz_dir.path().join("audio");
    fs::create_dir_all(&data_dir).unwrap();
    fs::create_dir_all(&img_dir).unwrap();
    fs::create_dir_all(&audio_dir).unwrap();

    fs::write(
        data_dir.join("System.json"),
        format!(
            "{{\"encryptionKey\": \"{SAMPLE_KEY_HEX}\", \"hasEncryptedAudio\": true, \"hasEncryptedImages\": true}}"
        ),
    )
    .unwrap();

    let enc_png = img_dir.join("Actor1.PNG_"); // also tests uppercase extension
    let enc_ogg = audio_dir.join("Theme.ogg_");
    fs::write(&enc_png, encrypt_payload(plain_png, &key)).unwrap();
    fs::write(&enc_ogg, encrypt_payload(plain_ogg, &key)).unwrap();

    decrypt_game(mz_dir.path()).expect("decrypt MZ game");

    assert!(!enc_png.exists());
    assert!(!enc_ogg.exists());
    assert_eq!(fs::read(img_dir.join("Actor1.png")).unwrap(), plain_png);
    assert_eq!(fs::read(audio_dir.join("Theme.ogg")).unwrap(), plain_ogg);

    let updated_sys = fs::read_to_string(data_dir.join("System.json")).unwrap();
    assert!(updated_sys.contains("\"hasEncryptedAudio\":false"));
    assert!(updated_sys.contains("\"hasEncryptedImages\":false"));
}

#[test]
fn decrypt_game_rejects_duplicate_destinations() {
    let key: EncryptionKey = SAMPLE_KEY_HEX.parse().unwrap();
    let dir = TempDir::new("dup");
    let www_data = dir.path().join("www").join("data");
    let www_img = dir.path().join("www").join("img");
    fs::create_dir_all(&www_data).unwrap();
    fs::create_dir_all(&www_img).unwrap();

    fs::write(
        www_data.join("System.json"),
        format!("{{\"encryptionKey\": \"{SAMPLE_KEY_HEX}\"}}"),
    )
    .unwrap();

    // Both .rpgmvp and .png_ map to Title.png
    fs::write(www_img.join("Title.rpgmvp"), encrypt_payload(b"a", &key)).unwrap();
    fs::write(www_img.join("Title.png_"), encrypt_payload(b"b", &key)).unwrap();

    let err = decrypt_game(dir.path()).expect_err("should detect duplicate destination");
    assert!(matches!(err, DecryptGameError::DuplicateDestination { .. }));
}
