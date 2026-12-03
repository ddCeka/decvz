use std::path::PathBuf;

use walkdir::DirEntry;

pub(super) struct Plan {
    pub(super) source: PathBuf,
    pub(super) dest: PathBuf,
}

impl Plan {
    pub(super) fn new(entry: DirEntry) -> Option<Plan> {
        let source = entry.into_path();
        if !source.is_file() {
            return None;
        }

        let ext = source.extension()?.to_str()?;
        let ext = match ext {
            "rpgmvo" | "ogg_" => "ogg",
            "rpgmvm" | "m4a_" => "m4a",
            "rpgmvp" | "png_" => "png",
            _ => return None,
        };
        let dest = source.with_extension(ext);

        Some(Self { source, dest })
    }
}
