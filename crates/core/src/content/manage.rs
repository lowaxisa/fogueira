//! Operações por item instalado: desativar/reativar e excluir.

use crate::error::{FogueiraError, Result};
use crate::instance::Instance;
use crate::paths::Paths;

use super::index::{remove_entry, set_enabled};
use super::scan::InstalledContent;

fn item_path(paths: &Paths, instance: &Instance, item: &InstalledContent) -> std::path::PathBuf {
    instance
        .game_dir(paths)
        .join(&item.subdir)
        .join(&item.filename)
}

/// Alterna ativo/desativado (renomeia sufixo `.disabled` + índice).
/// Retorna o novo estado `enabled`.
pub fn toggle_content(paths: &Paths, instance: &Instance, item: &InstalledContent) -> Result<bool> {
    let from = item_path(paths, instance, item);
    let to = if item.enabled {
        let mut name = item.filename.clone();
        name.push_str(".disabled");
        from.with_file_name(name)
    } else {
        let base = item
            .filename
            .strip_suffix(".disabled")
            .unwrap_or(&item.filename)
            .to_string();
        from.with_file_name(base)
    };
    std::fs::rename(&from, &to).map_err(|e| FogueiraError::io(&from, e))?;
    let new_enabled = !item.enabled;
    set_enabled(&instance.dir(paths), &item.base_filename, new_enabled)?;
    Ok(new_enabled)
}

/// Remove só o arquivo/pasta do disco, preservando o índice.
pub fn delete_content_file(
    paths: &Paths,
    instance: &Instance,
    item: &InstalledContent,
) -> Result<()> {
    let path = item_path(paths, instance, item);
    if path.is_dir() {
        std::fs::remove_dir_all(&path).map_err(|e| FogueiraError::io(&path, e))?;
    } else {
        std::fs::remove_file(&path).map_err(|e| FogueiraError::io(&path, e))?;
    }
    Ok(())
}

/// Remove o arquivo/pasta do disco e a entrada do índice.
pub fn delete_content(paths: &Paths, instance: &Instance, item: &InstalledContent) -> Result<()> {
    delete_content_file(paths, instance, item)?;
    remove_entry(&instance.dir(paths), &item.base_filename)
}
