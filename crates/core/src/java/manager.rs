//! Gerenciador de JVMs: download, verificação, extração e flags de desempenho.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::error::{FogueiraError, Result};
use crate::fogo::value::Value;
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
    if let Some(provider) = provider {
        return find_java_exe(&base.join(sanitize_id(provider)));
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

fn java_exe_name() -> &'static str {
    if cfg!(windows) { "java.exe" } else { "java" }
}

/// Caminhos prováveis de executável Java do sistema (mecânica genérica,
/// sem nome de fornecedor): `$JAVA_HOME/bin`, cada entrada do `PATH` e,
/// por SO, as raízes padrão de JVM enumeradas um nível (filho/bin +
/// filho/Contents/Home/bin pelo layout macOS). Quem escolhe entre eles
/// é o driver detector `load` com `meta.default` + `java_exe`, não este código.
fn java_candidate_paths() -> Vec<PathBuf> {
    let exe = java_exe_name();
    let mut out: Vec<PathBuf> = Vec::new();
    let mut push = |path: PathBuf| {
        if !out.contains(&path) {
            out.push(path);
        }
    };
    if let Ok(home) = std::env::var("JAVA_HOME")
        && !home.trim().is_empty()
    {
        push(PathBuf::from(home).join("bin").join(exe));
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            push(dir.join(exe));
        }
    }
    let roots: Vec<PathBuf> = if cfg!(windows) {
        ["ProgramFiles", "ProgramFiles(x86)"]
            .iter()
            .filter_map(|var| std::env::var_os(var).map(PathBuf::from))
            .collect()
    } else if cfg!(target_os = "macos") {
        vec![
            PathBuf::from("/Library/Java/JavaVirtualMachines"),
            PathBuf::from("/opt/homebrew/opt"),
            PathBuf::from("/usr/local/opt"),
        ]
    } else {
        vec![PathBuf::from("/usr/lib/jvm"), PathBuf::from("/opt")]
    };
    for root in roots {
        push(root.join("bin").join(exe));
        if let Ok(entries) = std::fs::read_dir(&root) {
            for entry in entries.flatten() {
                let dir = entry.path();
                if dir.is_dir() {
                    push(dir.join("bin").join(exe));
                    push(dir.join("Contents").join("Home").join("bin").join(exe));
                }
            }
        }
    }
    out
}

/// Major do executável, extraído pelo driver detector (`java_major`):
/// o núcleo roda `-version`, passa a saída (`ctx.output`) e o driver
/// devolve o major — o esquema de versionamento do Java mora no `.f`.
///
/// Driver sem `java_major` (ou saída ilegível) não verifica nada:
/// o candidato é rejeitado (a detecção de sistema é só um atalho).
fn exe_java_major(exe: &Path, driver: &crate::drivers::Driver) -> Option<u32> {
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("-version");
    crate::util::hide_console_window(&mut cmd);
    let output = cmd.output().ok()?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let mut ctx = std::collections::HashMap::new();
    ctx.insert("output".to_string(), Value::str(text));
    match driver.call("java_major", Value::map(ctx)).ok()? {
        Value::Number(n) if n >= 0.0 => Some(n as u32),
        _ => None,
    }
}

/// Detector genérico (`load`, capacidade `runtime`, meta `default`):
/// o driver escolhe o executável (pasta das JVMs fundo via `fs`
/// read-only + candidatos de sistema) e extrai o major da saída de
/// `-version`; o núcleo só roda o executável para obter a saída.
/// Só devolve caminho — nunca roda JVM por conta própria.
fn detect_system_java(
    registry: &crate::drivers::DriverRegistry,
    paths: &Paths,
    major: u32,
) -> Option<PathBuf> {
    let driver = registry.default_java_detector()?;
    let candidates = java_candidate_paths();
    let mut ctx = std::collections::HashMap::new();
    ctx.insert("major".to_string(), Value::Number(major as f64));
    ctx.insert("os".to_string(), Value::str(runtime_os().to_string()));
    ctx.insert("arch".to_string(), Value::str(runtime_arch().to_string()));
    ctx.insert(
        "java_dir".to_string(),
        Value::str(paths.java().to_string_lossy().into_owned()),
    );
    ctx.insert(
        "candidates".to_string(),
        Value::list(
            candidates
                .iter()
                .map(|path| Value::str(path.to_string_lossy().into_owned()))
                .collect(),
        ),
    );
    let value = driver.call("java_exe", Value::map(ctx)).ok()?;
    let Value::Str(path) = value else {
        return None;
    };
    let exe = PathBuf::from(&*path);
    // O driver `runtime` só pode devolver caminho que o host ofereceu:
    // a pasta gerenciada de JVMs ou um candidato de sistema. Sem isso um
    // `.f` faria o núcleo executar (`-version`) qualquer binário do host.
    let exe_real = std::fs::canonicalize(&exe).ok()?;
    let in_java_dir = std::fs::canonicalize(paths.java())
        .ok()
        .is_some_and(|root| exe_real.starts_with(root));
    let offered = candidates
        .iter()
        .filter_map(|candidate| std::fs::canonicalize(candidate).ok())
        .any(|candidate| candidate == exe_real);
    if !in_java_dir && !offered {
        return None;
    }
    if exe_java_major(&exe, driver) == Some(major) {
        Some(exe)
    } else {
        None
    }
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
    // Sem provedor pinado, uma JVM de sistema detectada pelo driver
    // detector `load` com `meta.default` + `java_exe` vale antes de baixar outra.
    if provider.is_none()
        && let Some(exe) = detect_system_java(&registry, paths, major)
    {
        return Ok(exe);
    }
    // Quem baixa JVM precisa declarar `runtime_versions`; o lado `load`
    // (ex.: generic_runner) também tem a capacidade `runtime`, mas só
    // descreve flags/detecção e não pode ser escolhido como provedor.
    let driver = provider
        .and_then(|id| registry.by_id_and_capability(id, "runtime"))
        .filter(|driver| driver.has_function("runtime_versions"))
        .or_else(|| {
            registry
                .with_capability("runtime")
                .into_iter()
                .find(|driver| driver.has_function("runtime_versions"))
        })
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
    // Flags vêm do par `load` do provedor (mesmo id na pasta `load`), do
    // runner genérico marcado `default` ou de qualquer driver `runtime`
    // que de fato declare `runtime_flags`; nunca de um driver sem a função.
    let driver = provider
        .and_then(|id| registry.by_id_and_capability(id, "runtime"))
        .filter(|driver| driver.has_function("runtime_flags"))
        .or_else(|| provider.and_then(|id| registry.java_load_driver(id)))
        .or_else(|| registry.default_java_detector())
        .or_else(|| {
            registry
                .with_capability("runtime")
                .into_iter()
                .find(|driver| driver.has_function("runtime_flags"))
        });
    match driver {
        Some(driver) => super::runtime::FogoRuntime::new(driver)
            .flags(major)
            .unwrap_or_default(),
        None => Vec::new(),
    }
}
