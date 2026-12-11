//! Índice de proveniência por instância (`.fogueira-content.json`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{FogueiraError, Result};

/// Entrada do índice: de onde veio o arquivo instalado.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentEntry {
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub version_id: Option<String>,
    /// Nome do arquivo (sem sufixo `.disabled`).
    pub filename: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    /// Tipo de conteúdo (`mod`, `resourcepack`, `shader`, `datapack`, ...).
    pub kind: String,
    pub name: String,
}

fn default_enabled() -> bool {
    true
}

pub fn index_path(instance_dir: &Path) -> PathBuf {
    instance_dir.join(".fogueira-content.json")
}

pub fn load_index(instance_dir: &Path) -> Vec<ContentEntry> {
    match std::fs::read_to_string(index_path(instance_dir)) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

pub fn save_index(instance_dir: &Path, entries: &[ContentEntry]) -> Result<()> {
    let path = index_path(instance_dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| FogueiraError::io(parent, e))?;
    }
    let text = serde_json::to_string_pretty(entries)?;
    std::fs::write(&path, text).map_err(|e| FogueiraError::io(&path, e))
}

pub fn find_entry<'a>(entries: &'a [ContentEntry], filename: &str) -> Option<&'a ContentEntry> {
    entries.iter().find(|entry| entry.filename == filename)
}

pub fn record_install(instance_dir: &Path, entry: ContentEntry) -> Result<()> {
    record_install_many(instance_dir, std::slice::from_ref(&entry))
}

/// Grava várias entradas com uma única leitura+escrita do índice: cada
/// entrada substitui a anterior de mesmo `filename` (ordem preservada
/// entre as novas, como repetidos `record_install` sequenciais).
pub fn record_install_many(instance_dir: &Path, new_entries: &[ContentEntry]) -> Result<()> {
    if new_entries.is_empty() {
        return Ok(());
    }
    let mut entries = load_index(instance_dir);
    for entry in new_entries {
        entries.retain(|existing| existing.filename != entry.filename);
        entries.push(entry.clone());
    }
    save_index(instance_dir, &entries)
}

pub fn set_enabled(instance_dir: &Path, filename: &str, enabled: bool) -> Result<()> {
    let mut entries = load_index(instance_dir);
    for entry in &mut entries {
        if entry.filename == filename {
            entry.enabled = enabled;
        }
    }
    save_index(instance_dir, &entries)
}

pub fn remove_entry(instance_dir: &Path, filename: &str) -> Result<()> {
    let mut entries = load_index(instance_dir);
    entries.retain(|entry| entry.filename != filename);
    save_index(instance_dir, &entries)
}
