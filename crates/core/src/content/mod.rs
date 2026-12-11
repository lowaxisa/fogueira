//! Conteúdo instalável (mods, texturas, shaders, datapacks, modpacks).
//!
//! A fonte sabe **buscar/baixar**; quem sabe **onde instalar** é o driver do
//! loader da instância (`content_paths`). Sem loader não há instalação: o
//! núcleo não fixa pasta padrão de nenhum jogo.

pub mod index;
pub mod manage;
pub mod metadata;
pub mod scan;
pub mod version_range;

use std::collections::{BTreeMap, HashMap};
use std::io::Read as _;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

use serde::Deserialize;

use crate::error::{FogueiraError, Result};
use crate::http::{HttpClient, HttpRequest, download_file};
use crate::instance::{Instance, LoaderRef};
use crate::languages::Text;
use crate::loaders::FogoLoader;
use crate::paths::Paths;
use crate::sources::{ContentKind, VersionFile};

fn invalid_path(texts: &HashMap<Text, String>, path: &str) -> FogueiraError {
    FogueiraError::msg(crate::languages::tr_repl(
        Text::CoreErrorInvalidPath,
        texts,
        &[("path", path.to_string())],
    ))
}

/// Nome de arquivo simples (sem separadores nem `..`): único componente
/// `Normal` e igual ao nome cru. Impede traversal via `VersionFile.filename`
/// vindo de um driver/fonte.
fn plain_filename(filename: &str, texts: &HashMap<Text, String>) -> Result<String> {
    let path = Path::new(filename);
    let mut components = path.components();
    let ok = matches!(components.next(), Some(Component::Normal(_)))
        && components.next().is_none()
        && !filename.is_empty()
        && !filename.contains('/')
        && !filename.contains('\\');
    if ok {
        Ok(filename.to_string())
    } else {
        Err(FogueiraError::msg(crate::languages::tr_repl(
            Text::CoreErrorInvalidFilename,
            texts,
            &[("filename", filename.to_string())],
        )))
    }
}

/// Junta `rel` a `base` garantindo que o destino fique dentro de `base`:
/// `rel` precisa ser relativo e só ter componentes `Normal`/`CurDir`
/// (nada de `..`, raiz ou prefixo). Impede traversal via caminhos de
/// `.mrpack`/driver maliciosos.
fn safe_join(base: &Path, rel: &Path, texts: &HashMap<Text, String>) -> Result<PathBuf> {
    for component in rel.components() {
        match component {
            Component::Normal(_) | Component::CurDir => {}
            _ => return Err(invalid_path(texts, &rel.to_string_lossy())),
        }
    }
    let dest = base.join(rel);
    if dest.starts_with(base) {
        Ok(dest)
    } else {
        Err(invalid_path(texts, &rel.to_string_lossy()))
    }
}

/// Tipo de conteúdo derivado da primeira pasta do caminho no `.mrpack`.
fn kind_from_path(path: &str) -> String {
    match Path::new(path).components().next() {
        Some(Component::Normal(first)) => match first.to_string_lossy().as_ref() {
            "mods" => "mod".to_string(),
            "resourcepacks" => "resourcepack".to_string(),
            "shaderpacks" => "shader".to_string(),
            "datapacks" => "datapack".to_string(),
            other => other.to_string(),
        },
        _ => "mod".to_string(),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn install_content_file(
    paths: &Paths,
    instance: &Instance,
    http: &Rc<dyn HttpClient>,
    loader_driver: Option<&FogoLoader>,
    kind: ContentKind,
    file: &VersionFile,
    provenance: Option<&index::ContentEntry>,
    progress: &(dyn Fn(String) + Sync),
) -> Result<PathBuf> {
    let dirs = match loader_driver {
        Some(driver) => driver.content_paths()?,
        None => {
            return Err(crate::languages::err_default(
                Text::CoreErrorNoLoaderDriver,
                &[],
            ));
        }
    };
    let sub = dirs.for_kind(kind);
    let texts = crate::languages::dictionary(paths, &crate::languages::current_language(paths));
    let filename = plain_filename(&file.filename, &texts)?;
    let dest_dir = instance.game_dir(paths).join(sub);
    let dest = safe_join(&dest_dir, Path::new(&filename), &texts)?;
    progress(crate::languages::tr_repl(
        Text::CoreContentInstalling,
        &texts,
        &[("filename", filename.clone()), ("dir", sub.to_string())],
    ));
    download_file(http.as_ref(), &file.url, &dest, file.sha1.as_deref())
        .map_err(FogueiraError::msg)?;
    if let Some(entry) = provenance {
        let mut entry = entry.clone();
        entry.filename = filename;
        index::record_install(&instance.dir(paths), entry)?;
    }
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
            .map(|driver| driver.is_domain_driver() && driver.has_capability("loader"))
            .unwrap_or(false);
        if known {
            return candidate;
        }
    }
    fallback.unwrap_or_else(LoaderRef::unspecified)
}

#[allow(clippy::too_many_arguments)]
pub fn install_modpack(
    paths: &Paths,
    owner: &str,
    http: &Rc<dyn HttpClient>,
    mrpack_url: &str,
    mrpack_sha1: Option<&str>,
    name_hint: &str,
    provenance_source: Option<&str>,
    progress: &(dyn Fn(String) + Sync),
) -> Result<Instance> {
    let texts = crate::languages::dictionary(paths, &crate::languages::current_language(paths));
    progress(crate::languages::tr(Text::CoreModpackDownloading, &texts).to_string());
    let req = HttpRequest {
        method: "GET".to_string(),
        url: mrpack_url.to_string(),
        headers: Vec::new(),
        body: None,
    };
    let bytes = http.download(req).map_err(|e| {
        FogueiraError::msg(crate::languages::tr_repl(
            Text::CoreErrorModpackDownload,
            &texts,
            &[("error", e.to_string())],
        ))
    })?;
    if let Some(want) = mrpack_sha1 {
        let got = crate::http::sha1_hex(&bytes);
        if got != want {
            return Err(FogueiraError::msg(crate::languages::tr_repl(
                Text::CoreErrorModpackSha1,
                &texts,
                &[("want", want.to_string()), ("got", got)],
            )));
        }
    }

    let cursor = std::io::Cursor::new(bytes.clone());
    let mut archive = zip::ZipArchive::new(cursor).map_err(|e| {
        FogueiraError::msg(crate::languages::tr_repl(
            Text::CoreErrorModpackOpen,
            &texts,
            &[("error", e.to_string())],
        ))
    })?;
    let index_text = {
        let mut entry = archive.by_name("modrinth.index.json").map_err(|e| {
            FogueiraError::msg(crate::languages::tr_repl(
                Text::CoreErrorModpackIndexMissing,
                &texts,
                &[("error", e.to_string())],
            ))
        })?;
        let mut text = String::new();
        entry.read_to_string(&mut text).map_err(|e| {
            FogueiraError::msg(crate::languages::tr_repl(
                Text::CoreErrorModpackIndexRead,
                &texts,
                &[("error", e.to_string())],
            ))
        })?;
        text
    };
    let index: MrIndex = serde_json::from_str(&index_text)?;

    let game_version = index
        .dependencies
        .get("minecraft")
        .cloned()
        .ok_or_else(|| {
            FogueiraError::msg(
                crate::languages::tr(Text::CoreErrorModpackNoMinecraft, &texts).to_string(),
            )
        })?;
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
    // Entradas coletadas e gravadas em lote (um load+save só, em vez de um
    // por arquivo baixado). Se um arquivo falha no meio, o lote parcial é
    // gravado antes de propagar o erro — mesmo comportamento de quando cada
    // arquivo era registrado assim que baixava.
    let mut pending: Vec<index::ContentEntry> = Vec::new();
    for (done, file) in index.files.iter().enumerate() {
        if file.env.as_ref().and_then(|env| env.client.as_deref()) == Some("unsupported") {
            continue;
        }
        let step = (|| {
            let Some(url) = file.downloads.first() else {
                return Err(FogueiraError::msg(crate::languages::tr_repl(
                    Text::CoreErrorModpackNoDownload,
                    &texts,
                    &[("path", file.path.clone())],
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
            let dest = safe_join(&game_dir, Path::new(&file.path), &texts)?;
            download_file(http.as_ref(), url, &dest, file.hashes.sha1.as_deref())
                .map_err(FogueiraError::msg)?;
            if let Some(source) = provenance_source
                && let Some(basename) = Path::new(&file.path)
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            {
                pending.push(index::ContentEntry {
                    source: Some(source.to_string()),
                    project_id: None,
                    version_id: None,
                    filename: basename.clone(),
                    sha1: file.hashes.sha1.clone(),
                    enabled: true,
                    kind: kind_from_path(&file.path),
                    name: basename,
                });
            }
            Ok(())
        })();
        if let Err(err) = step {
            let _ = index::record_install_many(&instance.dir(paths), &pending);
            return Err(err);
        }
    }
    index::record_install_many(&instance.dir(paths), &pending)?;

    let cursor = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(cursor).map_err(|e| {
        FogueiraError::msg(crate::languages::tr_repl(
            Text::CoreErrorModpackOpen,
            &texts,
            &[("error", e.to_string())],
        ))
    })?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|e| {
            FogueiraError::msg(crate::languages::tr_repl(
                Text::CoreErrorModpackEntry,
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
        let stripped = rel
            .strip_prefix("overrides")
            .or_else(|_| rel.strip_prefix("client-overrides"));
        let Ok(rest) = stripped else {
            continue;
        };
        if rest.as_os_str().is_empty() {
            continue;
        }
        let dest = safe_join(&game_dir, rest, &texts)?;
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| FogueiraError::io(parent, e))?;
        }
        let mut out = std::fs::File::create(&dest).map_err(|e| FogueiraError::io(&dest, e))?;
        std::io::copy(&mut entry, &mut out).map_err(|e| FogueiraError::io(&dest, e))?;
    }

    Ok(instance)
}
