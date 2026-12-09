//! Gerenciador de JVMs: download, verificação, extração e flags de desempenho.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::error::{FogueiraError, Result};
use crate::http::{HttpClient, HttpRequest, sha256_hex};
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
    id.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '.' || ch == '-' || ch == '_' {
                ch
            } else {
                '-'
            }
        })
        .collect()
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

fn extract_zip(dest: &Path, bytes: &[u8]) -> Result<()> {
    let cursor = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(cursor)
        .map_err(|e| FogueiraError::msg(format!("abrir zip do runtime: {e}")))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|e| FogueiraError::msg(format!("ler entrada do runtime: {e}")))?;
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

fn extract_tar_gz(dest: &Path, bytes: &[u8]) -> Result<()> {
    let cursor = std::io::Cursor::new(bytes);
    let decoder = flate2::read::GzDecoder::new(cursor);
    let mut archive = tar::Archive::new(decoder);
    archive
        .unpack(dest)
        .map_err(|e| FogueiraError::msg(format!("extrair tar.gz do runtime: {e}")))?;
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

    let req = HttpRequest {
        method: "GET".to_string(),
        url: candidate.url.clone(),
        headers: Vec::new(),
        body: None,
    };
    let bytes = http
        .download(req)
        .map_err(|e| FogueiraError::msg(format!("download do runtime: {e}")))?;
    if let Some(want) = &candidate.sha256 {
        let got = sha256_hex(&bytes);
        if got != *want {
            return Err(FogueiraError::msg(format!(
                "SHA-256 divergente em {}: esperado {want}, obtido {got}",
                candidate.id
            )));
        }
    }

    let tmp = PathBuf::from(format!("{}.tmp", dest.display()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| FogueiraError::io(&tmp, e))?;
    match candidate.archive.as_str() {
        "zip" => extract_zip(&tmp, &bytes)?,
        "tar.gz" => extract_tar_gz(&tmp, &bytes)?,
        other => {
            return Err(FogueiraError::msg(format!(
                "formato de arquivo não suportado: {other}"
            )));
        }
    }
    let _ = std::fs::remove_dir_all(&dest);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| FogueiraError::io(parent, e))?;
    }
    std::fs::rename(&tmp, &dest).map_err(|e| FogueiraError::io(&dest, e))?;
    find_java_exe(&dest).ok_or_else(|| FogueiraError::msg("runtime extraído sem executável java"))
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
    .ok_or_else(|| FogueiraError::msg("nenhum driver de runtime disponível"))?;
    let runtime = super::runtime::FogoRuntime::new(driver);
    let candidates = runtime.versions(runtime_os(), runtime_arch(), major)?;
    let candidate = candidates
        .iter()
        .find(|candidate| match provider {
            Some(want) => candidate.id.to_lowercase().contains(&want.to_lowercase()),
            None => true,
        })
        .or_else(|| candidates.first())
        .ok_or_else(|| FogueiraError::msg("nenhum runtime encontrado para a versão"))?;
    ensure_runtime(paths, http, candidate, major)
}

pub fn flags_for(major: u32, memory_mb: u32) -> Vec<String> {
    let mut out = vec![format!("-Xms{memory_mb}M"), format!("-Xmx{memory_mb}M")];
    if major >= 8 {
        for flag in [
            "-XX:+UseG1GC",
            "-XX:+ParallelRefProcEnabled",
            "-XX:MaxGCPauseMillis=200",
            "-XX:+UnlockExperimentalVMOptions",
            "-XX:+DisableExplicitGC",
            "-XX:+AlwaysPreTouch",
            "-XX:G1NewSizePercent=30",
            "-XX:G1MaxNewSizePercent=40",
            "-XX:G1HeapRegionSize=8M",
            "-XX:G1ReservePercent=20",
            "-XX:G1HeapWastePercent=5",
            "-XX:G1MixedGCCountTarget=4",
            "-XX:InitiatingHeapOccupancyPercent=15",
            "-XX:G1MixedGCLiveThresholdPercent=90",
            "-XX:SurvivorRatio=32",
            "-XX:+PerfDisableSharedMem",
            "-XX:MaxTenuringThreshold=1",
            "-Dusing.aikars.flags=https://mcflags.emc.gs",
        ] {
            out.push(flag.to_string());
        }
    }
    out
}
