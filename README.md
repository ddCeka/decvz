# Decvz

A fast, parallel command-line tool and Rust library to decrypt encrypted assets in RPG Maker MV/MZ games.

## Features

- **Parallel Decryption:** Decrypts audio and image assets concurrently across CPU cores.
- **Crash-Safe Writes:** Writes decrypted files and `System.json` updates atomically via temporary files so interrupted runs never corrupt game data.
- **Automatic `System.json` Patching:** Sets `hasEncryptedAudio` and `hasEncryptedImages` to `false` once decryption finishes.
- **MV & MZ Support:** Automatically detects `www/data/System.json` (MV) and `data/System.json` (MZ), including files saved with a UTF-8 BOM.
- **Modular Core Library (`libdecvz`):** Reusable Rust crate with optional feature gates for zero-I/O byte decryption, `System.json` parsing, and full directory decryption.

## CLI Usage

```shell
decvz [OPTIONS] <game_dir>
```

Pass either the root game directory (containing `data/` or `www/data/`) or the `www/` directory directly:

```shell
decvz /path/to/game
decvz /path/to/game/www
```

### Options

| Flag | Description |
| ---- | ----------- |
| `-h`, `--help` | Print help message |
| `-V`, `--version` | Print version information |

## Decryption Rules

Extensions are matched case-insensitively:

| Encrypted Extension | Decrypted Extension | Asset Type |
| ------------------- | ------------------- | ---------- |
| `.rpgmvo` / `.ogg_` | `.ogg` | Audio (Ogg Vorbis) |
| `.rpgmvm` / `.m4a_` | `.m4a` | Audio (AAC / M4A) |
| `.rpgmvp` / `.png_` | `.png` | Image (PNG) |

## Library Usage (`libdecvz`)

Add `libdecvz` to your `Cargo.toml`:

```toml
[dependencies]
libdecvz = { version = "0.3.1", features = ["filesystem"] }
```

### Feature Flags

| Feature | Default | Description |
| ------- | ------- | ----------- |
| `system_json` | No | Enables `SystemJson` parsing and mutation via `serde_json`. |
| `filesystem` | No | Enables parallel directory decryption (`decrypt_game`) via `rayon` and `walkdir` (implies `system_json`). |

With no features enabled, `libdecvz` compiles with minimal dependencies (`hex`, `thiserror`) and provides in-memory decryption via `EncryptionKey`, `Encrypted`, and `DecryptedView`:

```rust
use libdecvz::{Encrypted, EncryptionKey};

let key: EncryptionKey = "d41d8cd98f00b204e9800998ecf8427e".parse()?;
let encrypted = Encrypted::new(encrypted_bytes)?;
let decrypted = encrypted.into_decrypted_view(&key);

let raw_bytes: &[u8] = decrypted.as_bytes();
```

## Workspace Layout

```text
crates/
├── core/   # libdecvz: core decryption, System.json parser, and filesystem runner
└── cli/    # decvz-cli: lightweight command-line interface
```

## Building & Testing

```shell
# Run all unit and integration tests across the workspace
cargo test --workspace --all-features

# Build an optimized release binary
cargo build --release
```

## Caveat

- Always create a backup of your game directory before decrypting, as encrypted source files are replaced in place.

## License

See [`LICENSE`](LICENSE).
