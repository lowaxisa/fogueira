//! Instalação vanilla executando o plano do driver `game` (ver `game.rs`):
//! client jar, libraries e assets com verificação SHA-1, idempotente.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::Deserialize;

use crate::error::{FogueiraError, Result};
use crate::http::{HttpClient, download_file, sha1_file, sha1_hex};
use crate::instance::Instance;
use crate::paths::Paths;

use super::game::{FogoGame, GamePlan, platform};

#[derive(Debug, Clone)]
pub struct InstalledVersion {
    pub plan: GamePlan,
    pub versions_dir: PathBuf,
    pub client_jar: Option<PathBuf>,
    pub version_json: PathBuf,
}

#[derive(Debug, Deserialize)]
struct AssetObject {
    hash: String,
}

#[derive(Debug, Deserialize)]
struct AssetIndexFile {
    #[serde(default)]
    objects: BTreeMap<String, AssetObject>,
}

fn ensure_sha1_file(dest: &std::path::Path, expected: Option<&str>) -> bool {
    if !dest.exists() {
        return false;
    }
    match expected {
        Some(want) => sha1_file(dest).ok().as_deref() == Some(want),
        None => true,
    }
}

pub(crate) fn maven_path_from_name(name: &str) -> String {
    let parts: Vec<&str> = name.split(':').collect();
    if parts.len() < 3 {
        return format!("{name}.jar");
    }
    let group = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    format!("{group}/{artifact}/{version}/{artifact}-{version}.jar")
}

fn load_cached_plan(path: &std::path::Path) -> Option<GamePlan> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn copy_file_if_different(src: &Path, dest: &Path) -> Result<()> {
    let same = match (std::fs::read(src), std::fs::read(dest)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if same {
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| FogueiraError::io(parent, e))?;
    }
    std::fs::copy(src, dest).map_err(|e| FogueiraError::io(dest, e))?;
    Ok(())
}

/// Quantas versões vanilla o cache global mantém (as mais recentes).
pub const MAX_CACHED_VERSIONS: usize = 3;

/// Mantém no máximo [`MAX_CACHED_VERSIONS`] versões no cache global,
/// apagando as mais antigas (nunca a versão em uso).
pub fn enforce_version_cache_limit(paths: &Paths, keep_id: &str) {
    let root = paths.versions();
    let Ok(entries) = std::fs::read_dir(&root) else {
        return;
    };
    let mut dirs: Vec<(std::time::SystemTime, PathBuf, String)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let modified = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        dirs.push((modified, path, name));
    }
    if dirs.len() <= MAX_CACHED_VERSIONS {
        return;
    }
    dirs.sort_by_key(|(modified, _, _)| *modified);
    let excess = dirs.len() - MAX_CACHED_VERSIONS;
    for (_, path, name) in dirs.iter().take(excess) {
        if name == keep_id {
            continue;
        }
        let _ = std::fs::remove_dir_all(path);
    }
}

pub fn ensure_version_installed(
    paths: &Paths,
    instance: &Instance,
    http: &Rc<dyn HttpClient>,
    version_id: &str,
    progress: &(dyn Fn(String) + Sync),
) -> Result<InstalledVersion> {
    let cache_dir = paths.versions().join(version_id);
    std::fs::create_dir_all(&cache_dir).map_err(|e| FogueiraError::io(&cache_dir, e))?;
    let versions_dir = instance.dir(paths).join("versions").join(version_id);
    std::fs::create_dir_all(&versions_dir).map_err(|e| FogueiraError::io(&versions_dir, e))?;

    let cache_json = cache_dir.join(format!("{version_id}.json"));
    let plan = match load_cached_plan(&cache_json) {
        Some(plan) => plan,
        None => {
            progress(format!("Preparando instalação de {version_id}…"));
            let game = FogoGame::mojang(http.clone())?;
            let plan = game.plan(version_id)?;
            let text = serde_json::to_string_pretty(&plan)?;
            std::fs::write(&cache_json, text).map_err(|e| FogueiraError::io(&cache_json, e))?;
            plan
        }
    };
    enforce_version_cache_limit(paths, version_id);

    let mut client_jar: Option<PathBuf> = None;
    if let Some(client) = &plan.client {
        let cache_jar = cache_dir.join(format!("{version_id}.jar"));
        if !ensure_sha1_file(&cache_jar, client.sha1.as_deref()) {
            progress("Baixando client jar (cache)…".to_string());
            download_file(
                http.as_ref(),
                &client.url,
                &cache_jar,
                client.sha1.as_deref(),
            )
            .map_err(FogueiraError::msg)?;
            progress("Client jar no cache.".to_string());
        }
        enforce_version_cache_limit(paths, version_id);
        let dest = versions_dir.join(format!("{version_id}.jar"));
        if !ensure_sha1_file(&dest, client.sha1.as_deref()) {
            progress("Copiando versão do cache para a instância…".to_string());
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| FogueiraError::io(parent, e))?;
            }
            std::fs::copy(&cache_jar, &dest).map_err(|e| FogueiraError::io(&dest, e))?;
        }
        client_jar = Some(dest);
    }

    let version_json = versions_dir.join(format!("{version_id}.json"));
    copy_file_if_different(&cache_json, &version_json)?;

    let mut needed_libs: Vec<(String, PathBuf, Option<String>)> = Vec::new();
    for lib in &plan.libraries {
        let Some(artifact) = &lib.artifact else {
            continue;
        };
        let rel = artifact
            .path
            .clone()
            .unwrap_or_else(|| maven_path_from_name(&lib.name));
        let dest = paths.libraries().join(&rel);
        if !ensure_sha1_file(&dest, artifact.sha1.as_deref()) {
            needed_libs.push((artifact.url.clone(), dest, artifact.sha1.clone()));
        }
    }
    let total_libs = plan
        .libraries
        .iter()
        .filter(|library| library.artifact.is_some())
        .count();
    let done_libs = AtomicUsize::new(total_libs - needed_libs.len());
    let next_lib = AtomicUsize::new(0);
    let first_lib_err: Mutex<Option<String>> = Mutex::new(None);
    let http_ref = http.as_ref();
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                loop {
                    let i = next_lib.fetch_add(1, Ordering::SeqCst);
                    if i >= needed_libs.len() {
                        break;
                    }
                    let (url, dest, sha1) = &needed_libs[i];
                    if let Err(err) = download_file(http_ref, url, dest, sha1.as_deref())
                        && let Ok(mut slot) = first_lib_err.lock()
                        && slot.is_none()
                    {
                        *slot = Some(err);
                        return;
                    }
                    let done_now = done_libs.fetch_add(1, Ordering::SeqCst) + 1;
                    if done_now.is_multiple_of(10) || done_now == total_libs {
                        progress(format!("Libraries: {done_now}/{total_libs}"));
                    }
                }
            });
        }
    });
    if let Ok(slot) = first_lib_err.lock()
        && let Some(err) = slot.as_ref()
    {
        return Err(FogueiraError::msg(err.clone()));
    }
    if total_libs > 0 {
        progress(format!("Libraries: {total_libs}/{total_libs}"));
    }

    if let Some(index) = &plan.asset_index
        && let Some(url) = &index.url
    {
        let indexes_dir = paths.assets().join("indexes");
        std::fs::create_dir_all(&indexes_dir).map_err(|e| FogueiraError::io(&indexes_dir, e))?;
        let index_path = indexes_dir.join(format!("{}.json", index.id));
        if !index_path.exists() {
            progress("Baixando índice de assets…".to_string());
            download_file(http.as_ref(), url, &index_path, None).map_err(FogueiraError::msg)?;
        }
        let text =
            std::fs::read_to_string(&index_path).map_err(|e| FogueiraError::io(&index_path, e))?;
        let parsed: AssetIndexFile = serde_json::from_str(&text)?;
        let objects_dir = paths.assets().join("objects");
        let mut needed_assets: Vec<(String, PathBuf, String)> = Vec::new();
        let mut total_assets = 0usize;
        for obj in parsed.objects.values() {
            if obj.hash.len() < 2 {
                continue;
            }
            total_assets += 1;
            let prefix = &obj.hash[..2];
            let dest = objects_dir.join(prefix).join(&obj.hash);
            if !dest.exists() {
                let url = format!(
                    "https://resources.download.minecraft.net/{prefix}/{}",
                    obj.hash
                );
                needed_assets.push((url, dest, obj.hash.clone()));
            }
        }
        let done_assets = AtomicUsize::new(total_assets - needed_assets.len());
        let next_asset = AtomicUsize::new(0);
        let first_asset_err: Mutex<Option<String>> = Mutex::new(None);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    loop {
                        let i = next_asset.fetch_add(1, Ordering::SeqCst);
                        if i >= needed_assets.len() {
                            break;
                        }
                        let (url, dest, hash) = &needed_assets[i];
                        if let Err(err) = download_file(http_ref, url, dest, Some(hash))
                            && let Ok(mut slot) = first_asset_err.lock()
                            && slot.is_none()
                        {
                            *slot = Some(err);
                            return;
                        }
                        let done_now = done_assets.fetch_add(1, Ordering::SeqCst) + 1;
                        if done_now.is_multiple_of(50) || done_now == total_assets {
                            progress(format!("Assets: {done_now}/{total_assets}"));
                        }
                    }
                });
            }
        });
        if let Ok(slot) = first_asset_err.lock()
            && let Some(err) = slot.as_ref()
        {
            return Err(FogueiraError::msg(err.clone()));
        }
        if total_assets > 0 {
            progress(format!("Assets: {total_assets}/{total_assets}"));
        }
    }

    Ok(InstalledVersion {
        plan,
        versions_dir,
        client_jar,
        version_json,
    })
}

fn natives_arch_suffix() -> &'static str {
    if cfg!(target_pointer_width = "64") {
        "64"
    } else {
        "32"
    }
}

pub fn ensure_natives_installed(
    paths: &Paths,
    instance: &Instance,
    installed: &InstalledVersion,
    http: &Rc<dyn HttpClient>,
    progress: &(dyn Fn(String) + Sync),
) -> Result<PathBuf> {
    let (os, _arch) = platform();
    let natives_dir = instance.game_dir(paths).join("natives");
    std::fs::create_dir_all(&natives_dir).map_err(|e| FogueiraError::io(&natives_dir, e))?;

    for lib in &installed.plan.libraries {
        let Some(template) = lib.natives.get(&os) else {
            continue;
        };
        let classifier_name = template.replace("${arch}", natives_arch_suffix());
        let Some(artifact) = lib.classifiers.get(&classifier_name) else {
            continue;
        };

        let marker_name: String = lib
            .name
            .chars()
            .map(|ch| if ch == ':' || ch == '.' { '_' } else { ch })
            .collect();
        let marker = natives_dir.join(format!(".extracted-{marker_name}"));
        let expected = artifact
            .sha1
            .clone()
            .unwrap_or_else(|| artifact.url.clone());
        if let Ok(existing) = std::fs::read_to_string(&marker)
            && existing.trim() == expected
        {
            continue;
        }

        progress(format!("Natives: {}…", lib.name));
        let req = crate::http::HttpRequest {
            method: "GET".to_string(),
            url: artifact.url.clone(),
            headers: Vec::new(),
            body: None,
        };
        let bytes = http
            .download(req)
            .map_err(|e| FogueiraError::msg(format!("download de natives: {e}")))?;
        if let Some(want) = &artifact.sha1 {
            let got = sha1_hex(&bytes);
            if got != *want {
                return Err(FogueiraError::msg(format!(
                    "SHA-1 divergente em natives de {}: esperado {want}, obtido {got}",
                    lib.name
                )));
            }
        }

        let cursor = std::io::Cursor::new(bytes);
        let mut archive = zip::ZipArchive::new(cursor)
            .map_err(|e| FogueiraError::msg(format!("abrir zip de natives: {e}")))?;
        for index in 0..archive.len() {
            let mut entry = archive
                .by_index(index)
                .map_err(|e| FogueiraError::msg(format!("ler entrada do zip: {e}")))?;
            if entry.is_dir() {
                continue;
            }
            let Some(rel) = entry.enclosed_name() else {
                continue;
            };
            if rel.to_string_lossy().starts_with("META-INF/") {
                continue;
            }
            let dest = natives_dir.join(&rel);
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| FogueiraError::io(parent, e))?;
            }
            let mut out = std::fs::File::create(&dest).map_err(|e| FogueiraError::io(&dest, e))?;
            std::io::copy(&mut entry, &mut out).map_err(|e| FogueiraError::io(&dest, e))?;
        }
        std::fs::write(&marker, &expected).map_err(|e| FogueiraError::io(&marker, e))?;
    }

    Ok(natives_dir)
}
