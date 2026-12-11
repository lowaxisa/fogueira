//! Gerenciador de JVMs: download, verificação, extração e flags de desempenho.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::error::{FogueiraError, Result};
use crate::http::{HttpClient, HttpRequest, sha256_hex};
use crate::languages::Text;
use crate::paths::Paths;

use super::runtime::RuntimeCandidate;

pub fn runtime_os() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

pub fn runtime_arch() -> &'static str {
    if cfg!(target_arch = "x86_64") {
        "x64"
    } else if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else if cfg!(target_arch = "x86") {
        "x32"
    } else {
        "x64"
    }
}

fn sanitize_id(id: &str) -> String {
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
    // Nunca "."/".." como componente: cai para um nome seguro.
    let cleaned = cleaned.trim_start_matches('.');
    if cleaned.is_empty() {
        "runtime".to_string()
    } else {
        cleaned.to_string()
    }
}

pub fn find_java_exe(root: &Path) -> Option<PathBuf> {
    let mut stack = vec![root.to_path_buf()];
    let mut visited = 0usize;
    while let Some(dir) = stack.pop() {
        visited += 1;
        if visited > 128 {
            break;
        }
        for name in ["java.exe", "java"] {
            let candidate = dir.join("bin").join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                }
            }
        }
    }
    None
}

pub fn installed_java(paths: &Paths, major: u32, provider: Option<&str>) -> Option<PathBuf> {
    let base = paths.java().join(major.to_string());
    if let Some(provider) = provider
        && let Some(exe) = find_java_exe(&base.join(sanitize_id(provider)))
    {
        return Some(exe);
    }
    if let Ok(entries) = std::fs::read_dir(&base) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir()
                && let Some(exe) = find_java_exe(&path)
            {
                return Some(exe);
            }
        }
    }
    None
}

fn extract_zip(paths: &Paths, dest: &Path, bytes: &[u8]) -> Result<()> {
    let cursor = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(cursor).map_err(|e| {
        crate::languages::err(paths, Text::CoreErrorOpenZip, &[("error", e.to_string())])
    })?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|e| {
            crate::languages::err(paths, Text::CoreErrorZipEntry, &[("error", e.to_string())])
        })?;
        if entry.is_dir() {
            continue;
        }
        let Some(rel) = entry.enclosed_name() else {
            continue;
        };
        let target = dest.join(&rel);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| FogueiraError::io(parent, e))?;
        }
        let mut out = std::fs::File::create(&target).map_err(|e| FogueiraError::io(&target, e))?;
        std::io::copy(&mut entry, &mut out).map_err(|e| FogueiraError::io(&target, e))?;
    }
    Ok(())
}

fn extract_tar_gz(paths: &Paths, dest: &Path, bytes: &[u8]) -> Result<()> {
    let cursor = std::io::Cursor::new(bytes);
    let decoder = flate2::read::GzDecoder::new(cursor);
    let mut archive = tar::Archive::new(decoder);
    archive.unpack(dest).map_err(|e| {
        crate::languages::err(
            paths,
            Text::CoreErrorRuntimeTar,
            &[("error", e.to_string())],
        )
    })?;
    Ok(())
}

pub fn ensure_runtime(
    paths: &Paths,
    http: &Rc<dyn HttpClient>,
    candidate: &RuntimeCandidate,
    major: u32,
) -> Result<PathBuf> {
    let dest = paths
        .java()
        .join(major.to_string())
        .join(sanitize_id(&candidate.id));
    if let Some(exe) = find_java_exe(&dest) {
        return Ok(exe);
    }

    // Artefato executável: sem SHA-256 declarado pelo driver, o download
    // é recusado (fail-closed) em vez de executado às cegas.
    let Some(want_sha256) = candidate.sha256.as_deref() else {
        return Err(crate::languages::err(
            paths,
            Text::CoreErrorRuntimeNoChecksum,
            &[("id", candidate.id.clone())],
        ));
    };

    let req = HttpRequest {
        method: "GET".to_string(),
        url: candidate.url.clone(),
        headers: Vec::new(),
        body: None,
    };
    let bytes = http.download(req).map_err(|e| {
        crate::languages::err(
            paths,
            Text::CoreErrorRuntimeDownload,
            &[("error", e.to_string())],
        )
    })?;
    let got = sha256_hex(&bytes);
    if got != want_sha256 {
        return Err(crate::languages::err(
            paths,
            Text::CoreErrorRuntimeSha256,
            &[
                ("id", candidate.id.clone()),
                ("want", want_sha256.to_string()),
                ("got", got),
            ],
        ));
    }

    let tmp = PathBuf::from(format!("{}.tmp", dest.display()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| FogueiraError::io(&tmp, e))?;
    match candidate.archive.as_str() {
        "zip" => extract_zip(paths, &tmp, &bytes)?,
        "tar.gz" => extract_tar_gz(paths, &tmp, &bytes)?,
        other => {
            return Err(crate::languages::err(
                paths,
                Text::CoreErrorRuntimeFormat,
                &[("other", other.to_string())],
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&dest);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| FogueiraError::io(parent, e))?;
    }
    std::fs::rename(&tmp, &dest).map_err(|e| FogueiraError::io(&dest, e))?;
    find_java_exe(&dest)
        .ok_or_else(|| crate::languages::err(paths, Text::CoreErrorRuntimeNoExe, &[]))
}

pub fn ensure_java(
    paths: &Paths,
    http: &Rc<dyn HttpClient>,
    major: u32,
    provider: Option<&str>,
) -> Result<PathBuf> {
    if let Some(exe) = installed_java(paths, major, provider) {
        return Ok(exe);
    }
    let registry = crate::drivers::DriverRegistry::load(paths, http.clone())?;
    let driver = match provider {
        Some(id) => registry
            .by_id(id)
            .filter(|driver| driver.has_capability("runtime")),
        None => None,
    }
    .or_else(|| registry.first_with_capability("runtime"))
    .ok_or_else(|| crate::languages::err(paths, Text::CoreErrorRuntimeNoDriver, &[]))?;
    let runtime = super::runtime::FogoRuntime::new(driver);
    let candidates = runtime.versions(runtime_os(), runtime_arch(), major)?;
    let candidate = candidates
        .iter()
        .find(|candidate| match provider {
            Some(want) => candidate.id.to_lowercase().contains(&want.to_lowercase()),
            None => true,
        })
        .or_else(|| candidates.first())
        .ok_or_else(|| crate::languages::err(paths, Text::CoreErrorRuntimeNone, &[]))?;
    ensure_runtime(paths, http, candidate, major)
}

/// Flags padrão da JVM do runtime selecionado, descritas pelo driver
/// (`runtime_flags`): o núcleo não conhece nenhuma flag fixa — quem
/// declara a política (heap/GC) é o driver do provedor escolhido
/// (`provider` ou o primeiro `runtime`). Qualquer falha (registro,
/// driver, formato) resulta em **nenhuma** flag extra, nunca em erro:
/// jogar sem tuning é melhor que não jogar.
pub fn java_flags(
    paths: &Paths,
    http: &Rc<dyn HttpClient>,
    provider: Option<&str>,
    major: u32,
) -> Vec<String> {
    let Ok(registry) = crate::drivers::DriverRegistry::load(paths, http.clone()) else {
        return Vec::new();
    };
    let download_driver = provider
        .and_then(|id| registry.by_id(id))
        .filter(|driver| driver.has_capability("runtime"))
        .or_else(|| registry.first_with_capability("runtime"));
    // Flags vêm do par `load` (capacidade `runtime-load`) do mesmo
    // provedor, emparelhado pelo id do meta; sem par, o próprio driver
    // de download responde (driver único download+load continua válido).
    let driver = download_driver.and_then(|driver| {
        registry
            .by_id_and_capability(&driver.id, "runtime-load")
            .or(Some(driver))
    });
    match driver {
        Some(driver) => super::runtime::FogoRuntime::new(driver)
            .flags(major)
            .unwrap_or_default(),
        None => Vec::new(),
    }
}
