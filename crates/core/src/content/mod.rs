//! Conteúdo instalável (mods, texturas, shaders, datapacks, modpacks).
//!
//! A fonte sabe **buscar/baixar**; quem sabe **onde instalar** é o driver do
//! loader da instância (`content_paths`). Sem loader, valem os padrões vanilla.

pub mod compat;
pub mod index;
pub mod manage;
pub mod metadata;
pub mod scan;
pub mod version_range;

use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::PathBuf;
use std::rc::Rc;

use serde::Deserialize;
use uuid::Uuid;

use crate::error::{FogueiraError, Result};
use crate::http::{HttpClient, HttpRequest, download_file};
use crate::instance::{Instance, LoaderRef};
use crate::languages::Text;
use crate::loaders::FogoLoader;
use crate::paths::Paths;
use crate::sources::{ContentKind, VersionFile};

pub fn install_content_file(
    paths: &Paths,
    instance: &Instance,
    http: &Rc<dyn HttpClient>,
    loader_driver: Option<&FogoLoader>,
    kind: ContentKind,
    file: &VersionFile,
    progress: &(dyn Fn(String) + Sync),
) -> Result<PathBuf> {
    let dirs = loader_driver
        .map(|driver| driver.content_paths())
        .unwrap_or_default();
    let sub = dirs.for_kind(kind);
    let dest = instance.game_dir(paths).join(sub).join(&file.filename);
    let texts = crate::languages::dictionary(paths, crate::languages::current_language(paths));
    progress(crate::languages::tr_repl(
        Text::CoreContentInstalling,
        &texts,
        &[
            ("filename", file.filename.clone()),
            ("dir", sub.to_string()),
        ],
    ));
    download_file(http.as_ref(), &file.url, &dest, file.sha1.as_deref())
        .map_err(FogueiraError::msg)?;
    Ok(dest)
}

#[derive(Debug, Deserialize)]
struct MrIndex {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    dependencies: BTreeMap<String, String>,
    #[serde(default)]
    files: Vec<MrFile>,
}

#[derive(Debug, Default, Deserialize)]
struct MrHashes {
    #[serde(default)]
    sha1: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MrEnv {
    #[serde(default)]
    client: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MrFile {
    path: String,
    #[serde(default)]
    hashes: MrHashes,
    #[serde(default)]
    downloads: Vec<String>,
    #[serde(default)]
    env: Option<MrEnv>,
}

fn loader_from_dependencies(
    dependencies: &BTreeMap<String, String>,
    registry: Option<&crate::drivers::DriverRegistry>,
) -> LoaderRef {
    // Genérico: qualquer chave além da do jogo (`minecraft`) é candidata —
    // tira o sufixo `-loader` e usa a chave se houver driver `loader` com
    // esse id no registro (sem conhecer nenhum nome de loader).
    let mut fallback: Option<LoaderRef> = None;
    for (key, version) in dependencies {
        if key == "minecraft" {
            continue;
        }
        let kind = key.strip_suffix("-loader").unwrap_or(key);
        let candidate = LoaderRef {
            kind: kind.to_string(),
            version: Some(version.clone()),
        };
        if fallback.is_none() {
            fallback = Some(candidate.clone());
        }
        let known = registry
            .and_then(|registry| registry.by_id(kind))
            .map(|driver| driver.has_capability("loader"))
            .unwrap_or(false);
        if known {
            return candidate;
        }
    }
    fallback.unwrap_or_else(LoaderRef::vanilla)
}

pub fn install_modpack(
    paths: &Paths,
    owner: Uuid,
    http: &Rc<dyn HttpClient>,
    mrpack_url: &str,
    mrpack_sha1: Option<&str>,
    name_hint: &str,
    progress: &(dyn Fn(String) + Sync),
) -> Result<Instance> {
    let texts = crate::languages::dictionary(paths, crate::languages::current_language(paths));
    progress(crate::languages::tr(Text::CoreModpackDownloading, &texts).to_string());
    let req = HttpRequest {
        method: "GET".to_string(),
        url: mrpack_url.to_string(),
        headers: Vec::new(),
        body: None,
    };
    let bytes = http
        .download(req)
        .map_err(|e| FogueiraError::msg(format!("download do modpack: {e}")))?;
    if let Some(want) = mrpack_sha1 {
        let got = crate::http::sha1_hex(&bytes);
        if got != want {
            return Err(FogueiraError::msg(format!(
                "SHA-1 divergente no modpack: esperado {want}, obtido {got}"
            )));
        }
    }

    let cursor = std::io::Cursor::new(bytes.clone());
    let mut archive = zip::ZipArchive::new(cursor)
        .map_err(|e| FogueiraError::msg(format!("abrir .mrpack: {e}")))?;
    let index_text = {
        let mut entry = archive
            .by_name("modrinth.index.json")
            .map_err(|e| FogueiraError::msg(format!("modrinth.index.json ausente: {e}")))?;
        let mut text = String::new();
        entry
            .read_to_string(&mut text)
            .map_err(|e| FogueiraError::msg(format!("ler modrinth.index.json: {e}")))?;
        text
    };
    let index: MrIndex = serde_json::from_str(&index_text)?;

    let game_version = index
        .dependencies
        .get("minecraft")
        .cloned()
        .ok_or_else(|| FogueiraError::msg("modpack sem dependência minecraft"))?;
    let registry = crate::drivers::DriverRegistry::load(paths, http.clone()).ok();
    let loader = loader_from_dependencies(&index.dependencies, registry.as_ref());
    let name = index
        .name
        .clone()
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| name_hint.to_string());
    let mut instance = Instance::new(name, game_version, owner);
    instance.loader = loader;
    instance.save(paths)?;
    let game_dir = instance.game_dir(paths);

    let total = index.files.len();
    for (done, file) in index.files.iter().enumerate() {
        if file.env.as_ref().and_then(|env| env.client.as_deref()) == Some("unsupported") {
            continue;
        }
        let Some(url) = file.downloads.first() else {
            return Err(FogueiraError::msg(format!(
                "arquivo do modpack sem download: {}",
                file.path
            )));
        };
        progress(crate::languages::tr_repl(
            Text::CoreModpackFile,
            &texts,
            &[
                ("done", (done + 1).to_string()),
                ("total", total.to_string()),
                ("path", file.path.clone()),
            ],
        ));
        let dest = game_dir.join(&file.path);
        download_file(http.as_ref(), url, &dest, file.hashes.sha1.as_deref())
            .map_err(FogueiraError::msg)?;
    }

    let cursor = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(cursor)
        .map_err(|e| FogueiraError::msg(format!("reabrir .mrpack: {e}")))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|e| FogueiraError::msg(format!("ler entrada do modpack: {e}")))?;
        if entry.is_dir() {
            continue;
        }
        let Some(rel) = entry.enclosed_name() else {
            continue;
        };
        let stripped = rel
            .strip_prefix("overrides")
            .or_else(|_| rel.strip_prefix("client-overrides"));
        let Ok(rest) = stripped else {
            continue;
        };
        if rest.as_os_str().is_empty() {
            continue;
        }
        let dest = game_dir.join(rest);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| FogueiraError::io(parent, e))?;
        }
        let mut out = std::fs::File::create(&dest).map_err(|e| FogueiraError::io(&dest, e))?;
        std::io::copy(&mut entry, &mut out).map_err(|e| FogueiraError::io(&dest, e))?;
    }

    Ok(instance)
}
