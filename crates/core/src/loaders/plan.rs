//! Execução do plano de loader: libraries/files e processors (Forge/NeoForge).

use std::io::Read as _;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

use crate::error::{FogueiraError, Result};
use crate::http::{HttpClient, download_file};
use crate::instance::Instance;
use crate::languages::Text;
use crate::minecraft::install::maven_path_from_name;
use crate::minecraft::launch::classpath_separator;
use crate::paths::Paths;

use super::{LoaderLibrary, LoaderPlan};

/// Junta `rel` a `base` mantendo só componentes normais: caminho absoluto,
/// `..` ou prefixo vindos de plano/installer nunca escapam de `base`.
fn safe_join_rel(base: &Path, rel: &str) -> PathBuf {
    let mut out = base.to_path_buf();
    for component in Path::new(rel).components() {
        if let Component::Normal(part) = component {
            out.push(part);
        }
    }
    out
}

pub(crate) fn library_dest(paths: &Paths, library: &LoaderLibrary) -> PathBuf {
    let rel = library
        .path
        .clone()
        .unwrap_or_else(|| maven_path_from_name(&library.name));
    safe_join_rel(&paths.libraries(), &rel)
}

/// Libraries declaradas no `version_json` cru (Fabric/Quilt antigos), já no
/// formato plano do contrato.
pub fn version_json_libraries(version_json: &serde_json::Value) -> Vec<LoaderLibrary> {
    let mut out = Vec::new();
    let Some(libraries) = version_json
        .get("libraries")
        .and_then(|value| value.as_array())
    else {
        return out;
    };
    for library in libraries {
        let name = match library.get("name").and_then(|value| value.as_str()) {
            Some(name) => name.to_string(),
            None => continue,
        };
        let Some(artifact) = library
            .get("downloads")
            .and_then(|downloads| downloads.get("artifact"))
        else {
            continue;
        };
        let Some(url) = artifact.get("url").and_then(|value| value.as_str()) else {
            continue;
        };
        out.push(LoaderLibrary {
            name,
            url: url.to_string(),
            sha1: artifact
                .get("sha1")
                .and_then(|value| value.as_str())
                .map(str::to_string),
            path: artifact
                .get("path")
                .and_then(|value| value.as_str())
                .map(str::to_string),
        });
    }
    out
}

pub fn version_json_main_class(version_json: &serde_json::Value) -> Option<String> {
    version_json
        .get("mainClass")
        .and_then(|value| value.as_str())
        .map(str::to_string)
}

/// Todas as libraries do loader (plano + version_json cru), sem duplicar por
/// caminho já resolvido.
pub fn all_loader_libraries(plan: &LoaderPlan, paths: &Paths) -> Vec<LoaderLibrary> {
    let mut out = plan.libraries.clone();
    if let Some(version_json) = &plan.version_json {
        for library in version_json_libraries(version_json) {
            let dest = library_dest(paths, &library);
            if !out
                .iter()
                .any(|existing| library_dest(paths, existing) == dest)
            {
                out.push(library);
            }
        }
    }
    out
}

fn read_manifest_main_class(
    jar: &Path,
    texts: &std::collections::HashMap<Text, String>,
) -> Result<String> {
    let bytes = std::fs::read(jar).map_err(|e| FogueiraError::io(jar, e))?;
    let cursor = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(cursor).map_err(|e| {
        FogueiraError::msg(crate::languages::tr_repl(
            Text::CoreErrorManifestOpen,
            texts,
            &[("jar", jar.display().to_string()), ("error", e.to_string())],
        ))
    })?;
    let mut entry = archive.by_name("META-INF/MANIFEST.MF").map_err(|e| {
        FogueiraError::msg(crate::languages::tr_repl(
            Text::CoreErrorManifestMissing,
            texts,
            &[("jar", jar.display().to_string()), ("error", e.to_string())],
        ))
    })?;
    let mut text = String::new();
    entry.read_to_string(&mut text).map_err(|e| {
        FogueiraError::msg(crate::languages::tr_repl(
            Text::CoreErrorManifestRead,
            texts,
            &[("error", e.to_string())],
        ))
    })?;
    for line in text.lines() {
        if let Some(value) = line.trim().strip_prefix("Main-Class:") {
            let value = value.trim();
            if !value.is_empty() {
                return Ok(value.to_string());
            }
        }
    }
    Err(FogueiraError::msg(crate::languages::tr_repl(
        Text::CoreErrorManifestNoMainClass,
        texts,
        &[("jar", jar.display().to_string())],
    )))
}

fn substitute_processor_arg(
    arg: &str,
    libraries_dir: &Path,
    client_jar: &Path,
    data: &std::collections::BTreeMap<String, String>,
) -> String {
    let mut result = arg.replace("{libraries}", &libraries_dir.to_string_lossy());
    result = result.replace("{minecraft}", &client_jar.to_string_lossy());
    for (key, value) in data {
        let token = format!("{{{key}}}");
        if result.contains(&token) {
            let resolved = if value.contains('/') {
                let candidate = libraries_dir.join(value);
                // Arquivos de `data` baixados como `files` ficam na raiz
                // de dados (<root>/<path>), não em libraries/.
                let root_candidate = libraries_dir
                    .parent()
                    .map(|root| root.join(value))
                    .unwrap_or_else(|| candidate.clone());
                if candidate.exists() {
                    candidate.to_string_lossy().into_owned()
                } else if root_candidate.exists() {
                    root_candidate.to_string_lossy().into_owned()
                } else {
                    value.clone()
                }
            } else {
                value.clone()
            };
            result = result.replace(&token, &resolved);
        }
    }
    result
}

pub fn ensure_loader_installed(
    paths: &Paths,
    instance: &Instance,
    http: &Rc<dyn HttpClient>,
    plan: &LoaderPlan,
    java_exe: &Path,
    client_jar: &Path,
    progress: &(dyn Fn(String) + Sync),
) -> Result<()> {
    let texts = crate::languages::dictionary(paths, &crate::languages::current_language(paths));
    for library in all_loader_libraries(plan, paths) {
        let dest = library_dest(paths, &library);
        let ok = dest.exists()
            && match &library.sha1 {
                Some(want) => crate::http::sha1_file(&dest)
                    .map(|got| got == *want)
                    .unwrap_or(false),
                None => true,
            };
        if !ok {
            progress(crate::languages::tr_repl(
                Text::CoreLoaderDownloadLibrary,
                &texts,
                &[("name", library.name.clone())],
            ));
            download_file(http.as_ref(), &library.url, &dest, library.sha1.as_deref())
                .map_err(FogueiraError::msg)?;
        }
    }

    for file in &plan.files {
        let dest = safe_join_rel(paths.root(), &file.path);
        let ok = dest.exists()
            && match &file.sha1 {
                Some(want) => crate::http::sha1_file(&dest)
                    .map(|got| got == *want)
                    .unwrap_or(false),
                None => true,
            };
        if !ok {
            progress(crate::languages::tr_repl(
                Text::CoreLoaderDownloadFile,
                &texts,
                &[("path", file.path.clone())],
            ));
            download_file(http.as_ref(), &file.url, &dest, file.sha1.as_deref())
                .map_err(FogueiraError::msg)?;
        }
    }

    let libraries_dir = paths.libraries();
    for processor in &plan.processors {
        if !processor.sides.is_empty() && !processor.sides.iter().any(|side| side == "client") {
            continue;
        }
        let main_jar = safe_join_rel(&libraries_dir, &processor.main);
        if !main_jar.exists() {
            return Err(FogueiraError::msg(crate::languages::tr_repl(
                Text::CoreErrorProcessorJar,
                &texts,
                &[("jar", main_jar.display().to_string())],
            )));
        }
        let main_class = read_manifest_main_class(&main_jar, &texts)?;
        let mut classpath_entries: Vec<PathBuf> =
            vec![safe_join_rel(&libraries_dir, &processor.main)];
        for entry in &processor.classpath {
            classpath_entries.push(safe_join_rel(&libraries_dir, entry));
        }
        for output in &processor.outputs {
            let substituted =
                substitute_processor_arg(output, &libraries_dir, client_jar, &plan.data);
            let target = PathBuf::from(&substituted);
            let target = if target.is_absolute() {
                target
            } else {
                instance.dir(paths).join(target)
            };
            // Só cria pastas dentro da raiz de dados/instância: output com
            // caminho absoluto fora dela não ganha diretório novo no disco.
            if let Some(parent) = target.parent()
                && (target.starts_with(instance.dir(paths)) || target.starts_with(paths.root()))
            {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        let args: Vec<String> = processor
            .args
            .iter()
            .map(|arg| substitute_processor_arg(arg, &libraries_dir, client_jar, &plan.data))
            .collect();
        progress(crate::languages::tr_repl(
            Text::CoreLoaderProcessor,
            &texts,
            &[("main", main_class.clone())],
        ));
        let joined = classpath_entries
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(classpath_separator());
        let mut processor_cmd = Command::new(java_exe);
        crate::util::hide_console_window(&mut processor_cmd);
        let status = processor_cmd
            .arg("-cp")
            .arg(&joined)
            .arg(&main_class)
            .args(&args)
            .current_dir(instance.dir(paths))
            .status()
            .map_err(|e| {
                FogueiraError::msg(crate::languages::tr_repl(
                    Text::CoreErrorProcessorRun,
                    &texts,
                    &[("main", main_class.clone()), ("error", e.to_string())],
                ))
            })?;
        if !status.success() {
            return Err(FogueiraError::msg(crate::languages::tr_repl(
                Text::CoreErrorProcessorExit,
                &texts,
                &[
                    ("main", main_class.clone()),
                    ("code", format!("{:?}", status.code())),
                ],
            )));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_main_class_from_manifest() {
        use std::io::Write as _;
        let mut buf = Vec::new();
        {
            let cursor = std::io::Cursor::new(&mut buf);
            let mut writer = zip::ZipWriter::new(cursor);
            writer
                .start_file(
                    "META-INF/MANIFEST.MF",
                    zip::write::SimpleFileOptions::default(),
                )
                .expect("entrada");
            writer
                .write_all(b"Manifest-Version: 1.0\r\nMain-Class: cpw.mods.Bootstrap\r\n\r\n")
                .expect("conteúdo");
            writer.finish().expect("finaliza");
        }
        let dir = std::env::temp_dir().join(format!("fogueira-manifest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("cria pasta");
        let jar = dir.join("proc.jar");
        std::fs::write(&jar, &buf).expect("escreve jar");
        assert_eq!(
            read_manifest_main_class(&jar, &std::collections::HashMap::new())
                .expect("lê manifesto"),
            "cpw.mods.Bootstrap"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
