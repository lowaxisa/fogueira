//! Instalação vanilla executando o plano do driver `game` (ver `game.rs`):
//! client jar, libraries e assets com verificação SHA-1, idempotente.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::Deserialize;

use crate::error::{FogueiraError, Result};
use crate::http::{HttpClient, download_file, sha1_file, sha1_hex};
use crate::instance::Instance;
use crate::languages::Text;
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

/// Baixa vários arquivos em paralelo (8 workers), verificando SHA-1 e
/// reportando progresso agregado a cada `step` itens.
#[allow(clippy::too_many_arguments)]
fn download_many(
    http: &dyn HttpClient,
    items: &[(String, PathBuf, Option<String>)],
    already_done: usize,
    total: usize,
    step: usize,
    progress_text: crate::languages::Text,
    texts: &std::collections::HashMap<crate::languages::Text, String>,
    progress: &(dyn Fn(String) + Sync),
) -> Result<()> {
    let done = AtomicUsize::new(already_done);
    let next = AtomicUsize::new(0);
    let first_err: Mutex<Option<String>> = Mutex::new(None);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    if i >= items.len() {
                        break;
                    }
                    let (url, dest, sha1) = &items[i];
                    if let Err(err) = download_file(http, url, dest, sha1.as_deref())
                        && let Ok(mut slot) = first_err.lock()
                        && slot.is_none()
                    {
                        *slot = Some(err);
                        return;
                    }
                    let done_now = done.fetch_add(1, Ordering::SeqCst) + 1;
                    if step > 0 && done_now.is_multiple_of(step) || done_now == total {
                        progress(crate::languages::tr_repl(
                            progress_text,
                            texts,
                            &[("done", done_now.to_string()), ("total", total.to_string())],
                        ));
                    }
                }
            });
        }
    });
    if let Ok(slot) = first_err.lock()
        && let Some(err) = slot.as_ref()
    {
        return Err(FogueiraError::msg(err.clone()));
    }
    if total > 0 {
        progress(crate::languages::tr_repl(
            progress_text,
            texts,
            &[("done", total.to_string()), ("total", total.to_string())],
        ));
    }
    Ok(())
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
    let mut excess = dirs.len() - MAX_CACHED_VERSIONS;
    for (_, path, name) in &dirs {
        if excess == 0 {
            break;
        }
        if name == keep_id {
            continue;
        }
        if std::fs::remove_dir_all(path).is_ok() {
            excess -= 1;
        }
    }
}

/// `version_id`/`index.id` como nome de arquivo/pasta: separadores e
/// qualquer caractere fora de `[A-Za-z0-9._-]` viram `-`; nunca
/// "."/".."/vazio. O id cru continua indo para o driver e as mensagens.
fn sanitize_file_id(id: &str) -> String {
    let cleaned: String = id
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '.' || ch == '-' || ch == '_' {
                ch
            } else {
                '-'
            }
        })
        .collect();
    let cleaned = cleaned.trim_start_matches('.');
    if cleaned.is_empty() {
        "version".to_string()
    } else {
        cleaned.to_string()
    }
}

/// Junta `rel` a `base` mantendo só componentes normais (idem a
/// `loaders::plan::safe_join_rel`): nada de `..`/absoluto vindo do plano.
fn safe_join_rel(base: &Path, rel: &str) -> PathBuf {
    let mut out = base.to_path_buf();
    for component in Path::new(rel).components() {
        if let Component::Normal(part) = component {
            out.push(part);
        }
    }
    out
}

pub fn ensure_version_installed(
    paths: &Paths,
    instance: &Instance,
    http: &Rc<dyn HttpClient>,
    version_id: &str,
    progress: &(dyn Fn(String) + Sync),
) -> Result<InstalledVersion> {
    let texts = crate::languages::dictionary(paths, &crate::languages::current_language(paths));
    let safe_id = sanitize_file_id(version_id);
    let cache_dir = paths.versions().join(&safe_id);
    std::fs::create_dir_all(&cache_dir).map_err(|e| FogueiraError::io(&cache_dir, e))?;
    let versions_dir = instance.dir(paths).join("versions").join(&safe_id);
    std::fs::create_dir_all(&versions_dir).map_err(|e| FogueiraError::io(&versions_dir, e))?;

    let cache_json = cache_dir.join(format!("{safe_id}.json"));
    // Hash do fonte do driver de jogo atual: plano em cache gerado por
    // outra versão do `.f` é refeito (sem isso, fix no driver nunca
    // chegava a quem já tinha a versão instalada).
    let driver_hash = crate::drivers::DriverRegistry::load(paths, http.clone())
        .ok()
        .and_then(|registry| {
            registry
                .first_with_capability("game")
                .map(|driver| crate::http::sha1_file(driver.filepath()).unwrap_or_default())
        })
        .unwrap_or_default();
    // Plano em cache antigo (sem o modelo de URL dos objetos) é refeito.
    let cached = load_cached_plan(&cache_json).filter(|plan| {
        plan.driver_hash == driver_hash
            && plan
                .asset_index
                .as_ref()
                .map(|index| index.url.is_none() || index.objects_url.is_some())
                .unwrap_or(true)
    });
    let plan = match cached {
        Some(plan) => plan,
        None => {
            progress(crate::languages::tr_repl(
                Text::CoreInstallPreparing,
                &texts,
                &[("version", version_id.to_string())],
            ));
            let registry = crate::drivers::DriverRegistry::load(paths, http.clone())?;
            let driver = registry.first_with_capability("game").ok_or_else(|| {
                FogueiraError::msg(
                    crate::languages::tr(Text::CoreErrorNoGameDriver, &texts).to_string(),
                )
            })?;
            let mut plan = FogoGame::new(driver).plan(version_id)?;
            plan.driver_hash = driver_hash.clone();
            let text = serde_json::to_string_pretty(&plan)?;
            std::fs::write(&cache_json, text).map_err(|e| FogueiraError::io(&cache_json, e))?;
            plan
        }
    };
    enforce_version_cache_limit(paths, &safe_id);

    let mut client_jar: Option<PathBuf> = None;
    if let Some(client) = &plan.client {
        let cache_jar = cache_dir.join(format!("{safe_id}.jar"));
        if !ensure_sha1_file(&cache_jar, client.sha1.as_deref()) {
            progress(crate::languages::tr(Text::CoreInstallClientCache, &texts).to_string());
            download_file(
                http.as_ref(),
                &client.url,
                &cache_jar,
                client.sha1.as_deref(),
            )
            .map_err(FogueiraError::msg)?;
            progress(crate::languages::tr(Text::CoreInstallClientCached, &texts).to_string());
        }
        enforce_version_cache_limit(paths, &safe_id);
        let dest = versions_dir.join(format!("{safe_id}.jar"));
        if !ensure_sha1_file(&dest, client.sha1.as_deref()) {
            progress(crate::languages::tr(Text::CoreInstallCopyToInstance, &texts).to_string());
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| FogueiraError::io(parent, e))?;
            }
            std::fs::copy(&cache_jar, &dest).map_err(|e| FogueiraError::io(&dest, e))?;
        }
        client_jar = Some(dest);
    }

    let version_json = versions_dir.join(format!("{safe_id}.json"));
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
        let dest = safe_join_rel(&paths.libraries(), &rel);
        if !ensure_sha1_file(&dest, artifact.sha1.as_deref()) {
            needed_libs.push((artifact.url.clone(), dest, artifact.sha1.clone()));
        }
    }
    let total_libs = plan
        .libraries
        .iter()
        .filter(|library| library.artifact.is_some())
        .count();
    download_many(
        http.as_ref(),
        &needed_libs,
        total_libs - needed_libs.len(),
        total_libs,
        10,
        crate::languages::Text::CoreProgressLibraries,
        &texts,
        progress,
    )?;

    if let Some(index) = &plan.asset_index
        && let Some(url) = &index.url
    {
        let indexes_dir = paths.assets().join("indexes");
        std::fs::create_dir_all(&indexes_dir).map_err(|e| FogueiraError::io(&indexes_dir, e))?;
        let index_path = indexes_dir.join(format!("{}.json", sanitize_file_id(&index.id)));
        // Com SHA-1 declarado, o cache também é conferido: divergente
        // força novo download (que já verifica o hash antes de gravar).
        let index_ok = index_path.exists()
            && match &index.sha1 {
                Some(want) => crate::http::sha1_file(&index_path)
                    .map(|got| got.eq_ignore_ascii_case(want))
                    .unwrap_or(false),
                None => true,
            };
        if !index_ok {
            progress(crate::languages::tr(Text::CoreInstallAssetsIndex, &texts).to_string());
            download_file(http.as_ref(), url, &index_path, index.sha1.as_deref())
                .map_err(FogueiraError::msg)?;
        }
        let text =
            std::fs::read_to_string(&index_path).map_err(|e| FogueiraError::io(&index_path, e))?;
        let parsed: AssetIndexFile = serde_json::from_str(&text)?;
        let objects_template = index.objects_url.as_deref().ok_or_else(|| {
            FogueiraError::msg(crate::languages::tr_repl(
                Text::CoreErrorAssetsTemplate,
                &texts,
                &[("version", plan.version_id.clone())],
            ))
        })?;
        let objects_dir = paths.assets().join("objects");
        let mut needed_assets: Vec<(String, PathBuf, Option<String>)> = Vec::new();
        let mut total_assets = 0usize;
        for obj in parsed.objects.values() {
            // Hash de objeto é sempre hex ASCII (40 no padrão Mojang);
            // qualquer outra forma é ignorada em vez de virar prefixo/
            // caminho inválido (nada de `&hash[..2]` em multibyte).
            if obj.hash.len() < 2 || !obj.hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                continue;
            }
            total_assets += 1;
            let prefix = &obj.hash[..2];
            let dest = objects_dir.join(prefix).join(&obj.hash);
            if !dest.exists() {
                let url = objects_template
                    .replace("{prefix}", prefix)
                    .replace("{hash}", &obj.hash);
                needed_assets.push((url, dest, Some(obj.hash.clone())));
            }
        }
        download_many(
            http.as_ref(),
            &needed_assets,
            total_assets - needed_assets.len(),
            total_assets,
            50,
            crate::languages::Text::CoreProgressAssets,
            &texts,
            progress,
        )?;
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
    let texts = crate::languages::dictionary(paths, &crate::languages::current_language(paths));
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

        progress(crate::languages::tr_repl(
            Text::CoreNatives,
            &texts,
            &[("name", lib.name.clone())],
        ));
        let req = crate::http::HttpRequest {
            method: "GET".to_string(),
            url: artifact.url.clone(),
            headers: Vec::new(),
            body: None,
        };
        let bytes = http.download(req).map_err(|e| {
            FogueiraError::msg(crate::languages::tr_repl(
                Text::CoreErrorNativesDownload,
                &texts,
                &[("error", e.to_string())],
            ))
        })?;
        if let Some(want) = &artifact.sha1 {
            let got = sha1_hex(&bytes);
            if got != *want {
                return Err(FogueiraError::msg(crate::languages::tr_repl(
                    Text::CoreErrorNativesSha1,
                    &texts,
                    &[
                        ("name", lib.name.clone()),
                        ("want", want.clone()),
                        ("got", got),
                    ],
                )));
            }
        }

        let cursor = std::io::Cursor::new(bytes);
        let mut archive = zip::ZipArchive::new(cursor).map_err(|e| {
            FogueiraError::msg(crate::languages::tr_repl(
                Text::CoreErrorOpenZip,
                &texts,
                &[("error", e.to_string())],
            ))
        })?;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).map_err(|e| {
                FogueiraError::msg(crate::languages::tr_repl(
                    Text::CoreErrorZipEntry,
                    &texts,
                    &[("error", e.to_string())],
                ))
            })?;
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
