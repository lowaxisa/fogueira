//! Varredura do conteúdo instalado (mods, texturas, shaders, datapacks).

use std::path::PathBuf;

use crate::error::Result;
use crate::instance::Instance;
use crate::loaders::ContentPaths;
use crate::paths::Paths;
use crate::sources::ContentKind;

use super::index::{ContentEntry, find_entry, load_index};
use super::metadata::{ModMetadata, read_mod_metadata, read_pack_format};

#[derive(Debug, Clone)]
pub struct InstalledContent {
    /// Nome atual em disco (com `.disabled` quando desativado).
    pub filename: String,
    /// Nome base (sem `.disabled`), chave do índice.
    pub base_filename: String,
    /// Subdiretório relativo ao game dir (decidido pelo loader).
    pub subdir: String,
    pub kind: ContentKind,
    pub enabled: bool,
    pub display_name: String,
    pub entry: Option<ContentEntry>,
    pub metadata: Option<ModMetadata>,
    pub pack_format: Option<u32>,
}

impl InstalledContent {
    pub fn key(&self) -> String {
        format!("{}/{}", self.subdir, self.filename)
    }
}

fn is_candidate(kind: ContentKind, path: &std::path::Path) -> bool {
    if path.is_dir() {
        return matches!(
            kind,
            ContentKind::Resourcepack | ContentKind::Shader | ContentKind::Datapack
        );
    }
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let base = name.strip_suffix(".disabled").unwrap_or(&name);
    match kind {
        ContentKind::Mod => base.to_lowercase().ends_with(".jar"),
        ContentKind::Resourcepack | ContentKind::Shader | ContentKind::Datapack => {
            base.to_lowercase().ends_with(".zip")
        }
        ContentKind::Modpack => false,
    }
}

pub fn scan_installed(
    paths: &Paths,
    instance: &Instance,
    loader_paths: &ContentPaths,
) -> Result<Vec<InstalledContent>> {
    let game_dir = instance.game_dir(paths);
    let instance_dir = instance.dir(paths);
    let entries = load_index(&instance_dir);
    let kinds: [(ContentKind, &str); 4] = [
        (ContentKind::Mod, &loader_paths.mods),
        (ContentKind::Resourcepack, &loader_paths.resourcepacks),
        (ContentKind::Shader, &loader_paths.shaderpacks),
        (ContentKind::Datapack, &loader_paths.datapacks),
    ];

    let mut out = Vec::new();
    for (kind, subdir) in kinds {
        let dir = game_dir.join(subdir);
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut items: Vec<PathBuf> = read.flatten().map(|entry| entry.path()).collect();
        items.sort();
        for path in items {
            if !is_candidate(kind, &path) {
                continue;
            }
            let filename = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let disabled = filename.ends_with(".disabled");
            let base = filename
                .strip_suffix(".disabled")
                .map(str::to_string)
                .unwrap_or_else(|| filename.clone());
            let entry = find_entry(&entries, &base).cloned();
            let metadata = if kind == ContentKind::Mod {
                read_mod_metadata(&path)
            } else {
                None
            };
            let pack_format = if kind == ContentKind::Resourcepack {
                read_pack_format(&path)
            } else {
                None
            };
            let display_name = metadata
                .as_ref()
                .and_then(|meta| meta.name.clone())
                .or_else(|| entry.as_ref().map(|entry| entry.name.clone()))
                .unwrap_or_else(|| base.clone());
            out.push(InstalledContent {
                filename,
                base_filename: base,
                subdir: subdir.to_string(),
                kind,
                enabled: !disabled,
                display_name,
                entry,
                metadata,
                pack_format,
            });
        }
    }
    Ok(out)
}
