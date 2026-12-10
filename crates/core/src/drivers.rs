//! Registro genérico de drivers Fogo.
//!
//! O núcleo **não conhece** nenhuma fonte/loader/runtime/jogo específico:
//! só carrega módulos `.f` **do disco**, lê o `meta()` de cada um (id, nome,
//! capacidades) e expõe chamadas genéricas por nome de função. Nada vem
//! embutido no runtime: o **boot** semeia os arquivos default desta versão
//! do executável em `<raiz>/{sources,loaders,runtimes,games}/` (só se
//! faltarem) — ver [`ensure_default_drivers`]. Depois disso, o registro
//! assume que os drivers estão nas pastas e só lê dali.

use std::cell::RefCell;
use std::rc::Rc;

use crate::error::{FogueiraError, Result};
use crate::fogo::{FogoModule, value::Value};
use crate::http::HttpClient;
use crate::paths::Paths;

/// Arquivos default desta versão do executável: `(subpasta, arquivo, conteúdo)`.
/// Usados **só** pelo boot para semear a pasta `fogueira/`; o runtime nunca
/// os lê como embutidos e nenhuma lógica ramifica por estes nomes — são
/// apenas caminhos de empacotamento dos arquivos `.f` shipped.
const DEFAULT_FILES: &[(&str, &str, &str)] = &[
    (
        "sources",
        "modrinth.f",
        include_str!("../assets/sources/modrinth.f"),
    ),
    (
        "loaders",
        "fabric.f",
        include_str!("../assets/loaders/fabric.f"),
    ),
    (
        "loaders",
        "quilt.f",
        include_str!("../assets/loaders/quilt.f"),
    ),
    (
        "loaders",
        "forge.f",
        include_str!("../assets/loaders/forge.f"),
    ),
    (
        "loaders",
        "neoforge.f",
        include_str!("../assets/loaders/neoforge.f"),
    ),
    (
        "runtimes",
        "temurin.f",
        include_str!("../assets/runtimes/temurin.f"),
    ),
    (
        "games",
        "mojang.f",
        include_str!("../assets/games/mojang.f"),
    ),
];

const USER_DIRS: [&str; 4] = ["sources", "loaders", "runtimes", "games"];

const SOURCE_GRANULAR: [&str; 5] = ["search", "project", "versions", "hash_lookup", "download"];

/// Metadados de um driver (extracto do `meta()`), serializável/leve.
#[derive(Debug, Clone)]
pub struct DriverInfo {
    pub id: String,
    pub name: String,
    pub capabilities: Vec<String>,
    pub kinds: Vec<String>,
}

/// Um módulo Fogo carregado, identificado pelo seu `meta()`.
pub struct Driver {
    pub id: String,
    pub name: String,
    pub api: u32,
    pub capabilities: Vec<String>,
    pub kinds: Vec<String>,
    module: RefCell<FogoModule>,
}

impl Driver {
    fn load(source: &str, http: Rc<dyn HttpClient>) -> Result<Self> {
        let mut module = FogoModule::from_source(source, http).map_err(|e| {
            crate::languages::err_default(
                crate::languages::Text::CoreErrorDriverLoad,
                &[("error", e.to_string())],
            )
        })?;
        let meta = module.call("meta", Vec::new()).map_err(|e| {
            crate::languages::err_default(
                crate::languages::Text::CoreErrorDriverMeta,
                &[("error", e.to_string())],
            )
        })?;
        let id = req_string(&meta, "id")?;
        let name = opt_string(&meta, "name").unwrap_or_else(|| id.clone());
        let mut capabilities = string_list(&meta, "capabilities");
        if capabilities
            .iter()
            .any(|capability| SOURCE_GRANULAR.contains(&capability.as_str()))
            && !capabilities.iter().any(|capability| capability == "source")
        {
            capabilities.push("source".to_string());
        }
        Ok(Self {
            id,
            name,
            api: opt_u32(&meta, "api").unwrap_or(1),
            capabilities,
            kinds: string_list(&meta, "kinds"),
            module: RefCell::new(module),
        })
    }

    pub fn info(&self) -> DriverInfo {
        DriverInfo {
            id: self.id.clone(),
            name: self.name.clone(),
            capabilities: self.capabilities.clone(),
            kinds: self.kinds.clone(),
        }
    }

    pub fn has_capability(&self, capability: &str) -> bool {
        self.capabilities.iter().any(|item| item == capability)
    }

    /// Chama `function(ctx)` do driver (contrato uniforme de todas as capacidades).
    pub fn call(&self, function: &str, ctx: Value) -> Result<Value> {
        self.module
            .borrow_mut()
            .call(function, vec![ctx])
            .map_err(|e| {
                crate::languages::err_default(
                    crate::languages::Text::CoreErrorDriverCall,
                    &[
                        ("id", self.id.clone()),
                        ("function", function.to_string()),
                        ("error", e.to_string()),
                    ],
                )
            })
    }
}

pub struct DriverRegistry {
    drivers: Vec<Driver>,
}

impl DriverRegistry {
    /// Carrega os drivers **do disco** (`<raiz>/{sources,loaders,runtimes,games}/*.f`).
    /// Assume que o boot já semeou os defaults (ver [`ensure_default_drivers`]).
    pub fn load(paths: &Paths, http: Rc<dyn HttpClient>) -> Result<Self> {
        let mut drivers: Vec<Driver> = Vec::new();

        for sub in USER_DIRS {
            let dir = paths.root().join(sub);
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            let mut files: Vec<std::path::PathBuf> =
                entries.flatten().map(|entry| entry.path()).collect();
            files.sort();
            for file in files {
                if file.extension().map(|ext| ext != "f").unwrap_or(true) {
                    continue;
                }
                let Ok(source) = std::fs::read_to_string(&file) else {
                    continue;
                };
                match Driver::load(&source, http.clone()) {
                    Ok(driver) => {
                        if let Some(existing) = drivers.iter_mut().find(|item| item.id == driver.id)
                        {
                            *existing = driver;
                        } else {
                            drivers.push(driver);
                        }
                    }
                    Err(err) => {
                        crate::logging::error(format!(
                            "driver do usuário ignorado ({}): {err}",
                            file.display()
                        ));
                    }
                }
            }
        }

        Ok(Self { drivers })
    }

    pub fn by_id(&self, id: &str) -> Option<&Driver> {
        self.drivers.iter().find(|driver| driver.id == id)
    }

    pub fn with_capability(&self, capability: &str) -> Vec<&Driver> {
        self.drivers
            .iter()
            .filter(|driver| driver.has_capability(capability))
            .collect()
    }

    pub fn first_with_capability(&self, capability: &str) -> Option<&Driver> {
        self.drivers
            .iter()
            .find(|driver| driver.has_capability(capability))
    }

    pub fn infos(&self) -> Vec<DriverInfo> {
        self.drivers.iter().map(Driver::info).collect()
    }
}

/// Boot: escreve os arquivos default desta versão do executável onde ainda
/// não existirem (nunca sobrescreve os do usuário). Retorna quantos criou.
pub fn ensure_default_drivers(paths: &Paths) -> Result<usize> {
    let mut created = 0usize;
    for (subdir, filename, contents) in DEFAULT_FILES {
        let dest = paths.root().join(subdir).join(filename);
        if dest.exists() {
            continue;
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| FogueiraError::io(parent, e))?;
        }
        std::fs::write(&dest, contents).map_err(|e| FogueiraError::io(&dest, e))?;
        created += 1;
    }
    Ok(created)
}

fn get(value: &Value, key: &str) -> Option<Value> {
    match value {
        Value::Map(map) => map.borrow().get(key).cloned(),
        _ => None,
    }
}

fn opt_string(value: &Value, key: &str) -> Option<String> {
    match get(value, key) {
        Some(Value::Str(text)) => Some(text.to_string()),
        Some(Value::Number(number)) => Some(number.to_string()),
        _ => None,
    }
}

fn req_string(value: &Value, key: &str) -> Result<String> {
    opt_string(value, key).ok_or_else(|| {
        crate::languages::err_default(
            crate::languages::Text::CoreErrorRequiredField,
            &[("key", key.to_string())],
        )
    })
}

fn string_list(value: &Value, key: &str) -> Vec<String> {
    match get(value, key) {
        Some(Value::List(items)) => items
            .borrow()
            .iter()
            .filter_map(|item| match item {
                Value::Str(text) => Some(text.to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn opt_u32(value: &Value, key: &str) -> Option<u32> {
    match get(value, key) {
        Some(Value::Number(number)) if number >= 0.0 => Some(number as u32),
        _ => None,
    }
}
