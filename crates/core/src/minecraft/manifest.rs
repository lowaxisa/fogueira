//! Manifesto de versões da Mojang (`version_manifest_v2.json`) e o JSON de
//! cada versão.

use std::rc::Rc;

use serde::Deserialize;

use crate::error::{FogueiraError, Result};
use crate::http::{HttpClient, get_text};

#[derive(Debug, Clone, Deserialize)]
pub struct VersionManifestEntry {
    pub id: String,

    #[serde(rename = "type")]
    pub kind: String,

    pub url: String,

    #[serde(default)]
    pub sha1: Option<String>,

    #[serde(default, rename = "releaseTime")]
    pub release_time: Option<String>,

    #[serde(default)]
    pub time: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct LatestVersions {
    #[serde(default)]
    pub release: Option<String>,
    #[serde(default)]
    pub snapshot: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct VersionManifest {
    #[serde(default)]
    pub latest: Option<LatestVersions>,

    #[serde(default)]
    pub versions: Vec<VersionManifestEntry>,
}

impl VersionManifest {
    pub fn find(&self, id: &str) -> Option<&VersionManifestEntry> {
        self.versions.iter().find(|entry| entry.id == id)
    }
}

pub const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

pub fn fetch_version_manifest(http: &Rc<dyn HttpClient>) -> Result<VersionManifest> {
    let text = get_text(http.as_ref(), MANIFEST_URL).map_err(FogueiraError::msg)?;
    Ok(serde_json::from_str(&text)?)
}

/// Busca de versão por trecho: mantém todo id que **contém** o texto em
/// qualquer posição (comparando pedaços do tamanho da consulta). Texto vazio
/// mantém tudo; espaços nas bordas são ignorados; sem distinção de caixa.
pub fn filter_version_ids<'a>(ids: &'a [String], query: &str) -> Vec<&'a str> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return ids.iter().map(String::as_str).collect();
    }
    ids.iter()
        .map(String::as_str)
        .filter(|id| id.to_lowercase().contains(&q))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filtro_por_trecho() {
        let ids = vec![
            "26.4".to_string(),
            "1.21.4".to_string(),
            "1.20.1".to_string(),
            "24w01a".to_string(),
        ];
        assert_eq!(
            filter_version_ids(&ids, ""),
            ids.iter().map(String::as_str).collect::<Vec<_>>()
        );
        assert_eq!(
            filter_version_ids(&ids, "1"),
            vec!["1.21.4", "1.20.1", "24w01a"]
        );
        assert_eq!(filter_version_ids(&ids, "a"), vec!["24w01a"]);
        assert_eq!(filter_version_ids(&ids, "26"), vec!["26.4"]);
        assert_eq!(filter_version_ids(&ids, " 1.2 "), vec!["1.21.4", "1.20.1"]);
        assert!(filter_version_ids(&ids, "999").is_empty());
    }
}
