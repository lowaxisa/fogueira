//! Metadados de mods lidos de dentro do jar/zip, nos formatos públicos
//! (`fabric.mod.json`, `quilt.mod.json`, `mods.toml`/`neoforge.mods.toml`).
//! São nomes de arquivos de formato (spec), não lógica de driver.

use std::io::Read as _;
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct ModMetadata {
    pub id: Option<String>,
    pub name: Option<String>,
    pub version: Option<String>,
    /// (dependência, faixa de versão) — ex.: `("minecraft", "[1.20,1.21)")`.
    pub depends: Vec<(String, String)>,
}

fn open_archive(path: &Path) -> Option<zip::ZipArchive<std::fs::File>> {
    zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()
}

fn read_entry(archive: &mut zip::ZipArchive<std::fs::File>, entry: &str) -> Option<String> {
    let mut entry_file = archive.by_name(entry).ok()?;
    let mut text = String::new();
    entry_file.read_to_string(&mut text).ok()?;
    Some(text)
}

fn read_zip_entry(path: &Path, entry: &str) -> Option<String> {
    read_entry(&mut open_archive(path)?, entry)
}

fn depends_from_value(value: &serde_json::Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Some(object) = value.as_object() else {
        return out;
    };
    for (key, item) in object {
        let range = match item {
            serde_json::Value::String(text) => text.clone(),
            serde_json::Value::Object(map) => map
                .get("version")
                .and_then(|value| value.as_str())
                .unwrap_or("*")
                .to_string(),
            _ => continue,
        };
        out.push((key.clone(), range));
    }
    out
}

fn parse_fabric_mod_json(text: &str) -> Option<ModMetadata> {
    let json: serde_json::Value = serde_json::from_str(text).ok()?;
    Some(ModMetadata {
        id: json
            .get("id")
            .and_then(|value| value.as_str())
            .map(str::to_string),
        name: json
            .get("name")
            .and_then(|value| value.as_str())
            .map(str::to_string),
        version: json
            .get("version")
            .and_then(|value| value.as_str())
            .map(str::to_string),
        depends: json
            .get("depends")
            .map(depends_from_value)
            .unwrap_or_default(),
    })
}

fn parse_quilt_mod_json(text: &str) -> Option<ModMetadata> {
    let json: serde_json::Value = serde_json::from_str(text).ok()?;
    let root = json.get("quilt_loader").unwrap_or(&json);
    Some(ModMetadata {
        id: root
            .get("id")
            .and_then(|value| value.as_str())
            .map(str::to_string),
        name: root
            .get("name")
            .and_then(|value| value.as_str())
            .map(str::to_string),
        version: root
            .get("version")
            .and_then(|value| value.as_str())
            .map(str::to_string),
        depends: root
            .get("depends")
            .map(depends_from_value)
            .unwrap_or_default(),
    })
}

fn toml_value(line: &str) -> Option<String> {
    let (_, value) = line.split_once('=')?;
    let value = value.trim();
    let value = value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .or_else(|| {
            value
                .strip_prefix('\'')
                .and_then(|value| value.strip_suffix('\''))
        })
        .unwrap_or(value);
    Some(value.to_string())
}

fn parse_mods_toml(text: &str) -> ModMetadata {
    let mut metadata = ModMetadata::default();
    let mut in_mods = false;
    let mut current_dep: Option<String> = None;
    let mut current_range: Option<String> = None;
    let mut current_mandatory = true;
    let flush = |metadata: &mut ModMetadata,
                 current_dep: &mut Option<String>,
                 current_range: &mut Option<String>,
                 current_mandatory: bool| {
        // Dependência opcional (`mandatory = false`) não desativa nada;
        // dependência sem faixa vale qualquer versão (`*`).
        if current_mandatory && let Some(dep) = current_dep.take() {
            let range = current_range.take().unwrap_or_else(|| "*".to_string());
            metadata.depends.push((dep, range));
        } else {
            current_dep.take();
            current_range.take();
        }
    };
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.starts_with("[[") {
            flush(
                &mut metadata,
                &mut current_dep,
                &mut current_range,
                current_mandatory,
            );
            in_mods = line.starts_with("[[mods]]");
            current_mandatory = true;
            continue;
        }
        if in_mods {
            if let Some(rest) = line.strip_prefix("modId") {
                if rest.trim_start().starts_with('=') && metadata.id.is_none() {
                    metadata.id = toml_value(line);
                }
            } else if let Some(rest) = line.strip_prefix("version") {
                if rest.trim_start().starts_with('=') && metadata.version.is_none() {
                    metadata.version = toml_value(line);
                }
            } else if line.starts_with("displayName") {
                metadata.name = toml_value(line);
            }
            continue;
        }
        if line.starts_with("modId") {
            current_dep = toml_value(line);
        } else if line.starts_with("versionRange") {
            current_range = toml_value(line);
        } else if line.starts_with("mandatory") {
            current_mandatory = toml_value(line)
                .map(|value| value != "false")
                .unwrap_or(true);
        }
    }
    flush(
        &mut metadata,
        &mut current_dep,
        &mut current_range,
        current_mandatory,
    );
    if metadata.name.is_none() {
        metadata.name = metadata.id.clone();
    }
    metadata
}

pub fn read_mod_metadata(path: &Path) -> Option<ModMetadata> {
    let mut archive = open_archive(path)?;
    if let Some(text) = read_entry(&mut archive, "fabric.mod.json")
        && let Some(metadata) = parse_fabric_mod_json(&text)
    {
        return Some(metadata);
    }
    if let Some(text) = read_entry(&mut archive, "quilt.mod.json")
        && let Some(metadata) = parse_quilt_mod_json(&text)
    {
        return Some(metadata);
    }
    for entry in ["META-INF/mods.toml", "META-INF/neoforge.mods.toml"] {
        if let Some(text) = read_entry(&mut archive, entry) {
            return Some(parse_mods_toml(&text));
        }
    }
    None
}

pub fn read_pack_format(path: &Path) -> Option<u32> {
    let text = if path.is_dir() {
        std::fs::read_to_string(path.join("pack.mcmeta")).ok()?
    } else {
        read_zip_entry(path, "pack.mcmeta")?
    };
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    json.get("pack")?
        .get("pack_format")?
        .as_u64()
        .map(|format| format as u32)
}
