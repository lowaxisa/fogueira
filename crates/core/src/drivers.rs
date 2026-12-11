//! Registro genérico de drivers Fogo.
//!
//! O núcleo **não conhece** nenhuma fonte/loader/runtime/jogo específico:
//! só carrega módulos `.f` **do disco**, lê o `meta()` de cada um (id, nome,
//! capacidades) e expõe chamadas genéricas por nome de função. Nada vem
//! embutido no runtime: o **boot** semeia os arquivos default desta versão
//! do executável em `<raiz>/drivers/{find,load,root,misc}/` (só se
//! faltarem) — ver [`ensure_default_drivers`]. Depois disso, o registro
//! assume que os drivers estão na pasta `drivers/` e só lê dali. Pastas de
//! categorias antigas não são mais lidas (ignora e semeia as novas).
//!
//! As pastas são **organização**: dizem a intenção do arquivo
//! (`find/` baixa, `load/` planeja/carrega, `root/` serviços,
//! `misc/` código qualquer/lib) e o Rust as usa para identificar os
//! drivers dos papéis de domínio — a busca do registro é sempre por
//! algo específico (capacidade + papel/pasta). A seleção de domínio
//! filtra pela capacidade **`module`**: quem tem `module` é
//! lib/módulo avulso, fora do domínio (um `fabric.f` com `module`
//! não aparece como loader). Tudo que nasce em `misc/` ganha
//! `module` automaticamente no loader — a única exceção por pasta,
//! concentrada no carregamento pra resto nenhum checar pasta de
//! novo; acessível só pelo registro (busca específica por id).
//!
//! Namespaces são **por capacidade**, até para `root`:
//! - `root` (só honrado em `root/`): super API — `fs` (raiz de dados),
//!   `process`, `http.download`, `path.exists`, serviços
//!   `start_on_boot`/`is_routine`.
//! - `runtime`: visão read-only de `java/` + `path.exists`.
//! - `network`: rede — `http.request`/`http.get`/`archive.json_at`
//!   (`http.download`, que escreve arquivo, continua sendo `root`).
//! - `register`: usar o registro — `register.function_export([...])`
//!   no topo exporta as funções do arquivo (chamáveis pelo `meta.id`)
//!   e `register.function_call(registro, função, args)` chama função
//!   exportada, com retorno. Sem a capacidade, o namespace nem é
//!   instalado (chamar no topo derruba o load) — ser `root` sozinho
//!   não dá registro.
//!
//! A capacidade **`module`** não libera namespace nenhum: é o
//! marcador genérico de "lib/módulo fora do domínio". A seleção
//! de domínio é um filtro por capacidade
//! (`iter_where(|d| !d.has_capability("module"))`, ver
//! [`Driver::is_domain_driver`]); `misc/` entra com ela de graça
//! via loader, e qualquer driver pode declará-la.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

use crate::error::{FogueiraError, Result};
use crate::fogo::stdlib::CallRegistry;
use crate::fogo::{FogoModule, value::Value};
use crate::http::HttpClient;
use crate::paths::Paths;

/// Arquivos default desta versão do executável: `(subpasta, arquivo, conteúdo)`.
/// Usados **só** pelo boot para semear a pasta `drivers/` da raiz de dados; o
/// runtime nunca os lê como embutidos e nenhuma lógica ramifica por estes
/// nomes — são apenas caminhos de empacotamento dos arquivos `.f` shipped.
const DEFAULT_FILES: &[(&str, &str, &str)] = &[
    (
        "find",
        "modrinth.f",
        include_str!("../assets/drivers/find/modrinth.f"),
    ),
    (
        "find",
        "mojang.f",
        include_str!("../assets/drivers/find/mojang.f"),
    ),
    (
        "find",
        "temurin.f",
        include_str!("../assets/drivers/find/temurin.f"),
    ),
    (
        "load",
        "vanilla.f",
        include_str!("../assets/drivers/load/vanilla.f"),
    ),
    (
        "load",
        "fabric.f",
        include_str!("../assets/drivers/load/fabric.f"),
    ),
    (
        "load",
        "quilt.f",
        include_str!("../assets/drivers/load/quilt.f"),
    ),
    (
        "load",
        "forge.f",
        include_str!("../assets/drivers/load/forge.f"),
    ),
    (
        "load",
        "neoforge.f",
        include_str!("../assets/drivers/load/neoforge.f"),
    ),
    (
        "load",
        "generic_runner.f",
        include_str!("../assets/drivers/load/generic_runner.f"),
    ),
    (
        "root",
        "boot.f",
        include_str!("../assets/drivers/root/boot.f"),
    ),
    (
        "root",
        "routine.f",
        include_str!("../assets/drivers/root/routine.f"),
    ),
    (
        "root",
        "utils.f",
        include_str!("../assets/drivers/root/utils.f"),
    ),
];

/// Subpastas de categoria dentro de `<raiz>/drivers/` (organização:
/// `find` baixa, `load` planeja/carrega, `root` serviços/super API,
/// `misc` código qualquer/lib — ganha a capacidade `module`
/// automaticamente no loader, e a seleção de domínio filtra
/// por ela (`c != "module"`), sem olhar a pasta).
const USER_DIRS: [&str; 4] = ["find", "load", "root", "misc"];

/// Intervalo padrão de uma rotina sem `interval_ms` no `meta()`.
const DEFAULT_ROUTINE_INTERVAL_MS: u64 = 5_000;

const SOURCE_GRANULAR: [&str; 5] = ["search", "project", "versions", "hash_lookup", "download"];

/// Metadados de um driver (extracto do `meta()`), serializável/leve.
#[derive(Debug, Clone)]
pub struct DriverInfo {
    pub id: String,
    pub name: String,
    pub capabilities: Vec<String>,
    pub kinds: Vec<String>,
    /// `mods` do meta: este driver (loader/game) suporta mods.
    pub supports_mods: bool,
    /// `default` do meta: loader padrão quando a instância não escolheu um.
    pub is_default: bool,
}

/// Um módulo Fogo carregado, identificado pelo seu `meta()`.
pub struct Driver {
    pub id: String,
    pub name: String,
    pub capabilities: Vec<String>,
    pub kinds: Vec<String>,
    /// Subpasta de categoria (`find`, `load`, `root`, `misc`).
    subdir: String,
    /// `start_on_boot` do meta (só honrado em root aceito).
    start_on_boot: bool,
    /// `is_routine` do meta (só honrado em root aceito).
    is_routine: bool,
    /// `routine_sleep_time` do meta (ms entre chamadas de `routine`).
    routine_sleep_time: Option<u64>,
    /// `mods` do meta: suporta mods (página de Conteúdo lê isto).
    supports_mods: bool,
    /// `default` do meta: loader padrão sem escolha na instância.
    is_default: bool,
    /// Capacidade `register` do meta: pode usar o registro
    /// (exportar e chamar funções registradas).
    can_use_register: bool,
    /// Caminho do arquivo `.f` (arg `call_filepath` p/ quem este chama).
    path: PathBuf,
    /// Funções que este módulo exporta ao registro via
    /// `register.function_export` (só honrado com a capacidade
    /// `register` no meta).
    allowed_calls: Vec<String>,
    module: Rc<FogoModule>,
}

impl Driver {
    fn load(
        source: &str,
        http: Rc<dyn HttpClient>,
        fs_root: Option<PathBuf>,
        calls: Rc<CallRegistry>,
        processes: Rc<crate::fogo::super_api::ProcessRegistry>,
        subdir: &str,
        filepath: PathBuf,
    ) -> Result<Self> {
        // Gating estrito: as capacidades vêm da sonda do `meta()`,
        // ANTES de executar o topo — sem `register` no meta, o
        // namespace nem existe (um `function_export` no topo derruba
        // o load); idem `network`, super API e a visão das JVMs.
        // Parse único: a sonda do `meta()` e a carga gated consomem a
        // mesma AST (sonda ainda **antes** de instalar namespaces e de
        // rodar o topo — ordem de gating idêntica à de antes).
        let stmts = FogoModule::parse_source(source).map_err(|e| {
            crate::languages::err_default(
                crate::languages::Text::CoreErrorDriverMeta,
                &[("error", e.to_string())],
            )
        })?;
        let meta = FogoModule::probe_meta_from_program(&stmts).map_err(|e| {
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
        // Única exceção por pasta no loader — pra seleção ficar
        // genérica: tudo em `misc/` é lib/módulo avulso e ganha a
        // capacidade `module` automaticamente. Daqui em diante
        // ninguém checa pasta pra isso de novo; o filtro de
        // domínio é só `has_capability("module")`.
        if subdir == "misc" && !capabilities.iter().any(|capability| capability == "module") {
            capabilities.push("module".to_string());
        }
        let is_module = capabilities.iter().any(|capability| capability == "module");
        let meta_bool = |key: &str| matches!(get(&meta, key), Some(Value::Bool(true)));
        let routine_sleep_time = match get(&meta, "routine_sleep_time") {
            Some(Value::Number(n)) if n > 0.0 => Some(n as u64),
            _ => None,
        };
        // Aceite como `root` só com pasta `root/` + capacidade `root`
        // declarada — só então ganha a super API (fs/process/download)
        // e as declarações de serviço (start_on_boot/is_routine).
        let is_root =
            subdir == "root" && capabilities.iter().any(|capability| capability == "root");
        let can_use_register = capabilities
            .iter()
            .any(|capability| capability == "register");
        let gates = crate::fogo::ModuleGates {
            register: can_use_register,
            network: capabilities
                .iter()
                .any(|capability| capability == "network"),
            root: if is_root { fs_root.clone() } else { None },
            java_root: if capabilities
                .iter()
                .any(|capability| capability == "runtime")
                && !is_module
            {
                fs_root.clone().map(|root| root.join("java"))
            } else {
                None
            },
        };
        let module = Rc::new(
            FogoModule::from_program_gated(
                stmts,
                http.clone(),
                calls,
                filepath.display().to_string(),
                processes,
                gates,
            )
            .map_err(|e| {
                crate::languages::err_default(
                    crate::languages::Text::CoreErrorDriverLoad,
                    &[("error", e.to_string())],
                )
            })?,
        );
        *module.api_state().caller_register.borrow_mut() = id.clone();
        let start_on_boot = is_root && meta_bool("start_on_boot");
        let is_routine = is_root && meta_bool("is_routine");
        let allowed_calls = module.api_state().allowed_call_functions.borrow().clone();
        Ok(Self {
            id,
            name,
            capabilities,
            kinds: string_list(&meta, "kinds"),
            subdir: subdir.to_string(),
            start_on_boot,
            is_routine,
            routine_sleep_time,
            supports_mods: meta_bool("mods"),
            is_default: meta_bool("default"),
            can_use_register,
            allowed_calls,
            path: filepath,
            module,
        })
    }

    /// Caminho do arquivo `.f` deste driver em disco.
    pub fn filepath(&self) -> &Path {
        &self.path
    }

    /// Módulo/lib avulso (capacidade `module`): fora da seleção
    /// de domínio, acessível só por busca específica no registro.
    pub fn is_module(&self) -> bool {
        self.has_capability("module")
    }

    /// Driver de domínio (sem a capacidade `module`): só estes
    /// entram na seleção de papéis (provedor, loader, fonte…).
    /// É o filtro genérico `c != "module"` — `misc/` cai nele
    /// porque o loader já carimbou `module` lá, não por checar pasta.
    pub fn is_domain_driver(&self) -> bool {
        !self.is_module()
    }

    pub fn info(&self) -> DriverInfo {
        DriverInfo {
            id: self.id.clone(),
            name: self.name.clone(),
            capabilities: self.capabilities.clone(),
            kinds: self.kinds.clone(),
            supports_mods: self.supports_mods,
            is_default: self.is_default,
        }
    }

    pub fn has_capability(&self, capability: &str) -> bool {
        self.capabilities.iter().any(|item| item == capability)
    }

    /// Indica se o driver declara a função de topo (contrato opcional).
    pub fn has_function(&self, function: &str) -> bool {
        self.module.has_function(function)
    }

    /// Chama `function(ctx)` do driver (contrato uniforme de todas as capacidades).
    pub fn call(&self, function: &str, ctx: Value) -> Result<Value> {
        self.module.call(function, vec![ctx]).map_err(|e| {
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
    root: PathBuf,
    last_routine_run: RefCell<HashMap<String, Instant>>,
}

/// Contexto padrão das rotinas (`boot(ctx)`/`routine(ctx)`).
fn routine_ctx(root: &Path) -> Value {
    let mut map = HashMap::new();
    map.insert("root".to_string(), Value::str(root.display().to_string()));
    Value::map(map)
}

impl DriverRegistry {
    /// Carrega os drivers **do disco**
    /// (`<raiz>/drivers/{find,load,root,misc}/*.f`).
    /// Assume que o boot já semeou os defaults (ver [`ensure_default_drivers`]).
    /// Drivers de `root/` aceitos recebem a super API (fs/process/download);
    /// quem declara a capacidade `register` expõe ao registro as funções
    /// da sua lista (`register.function_export`) — inclusive em `misc/`.
    pub fn load(paths: &Paths, http: Rc<dyn HttpClient>) -> Result<Self> {
        let mut drivers: Vec<Driver> = Vec::new();
        let calls = Rc::new(CallRegistry::default());
        let processes = Rc::new(crate::fogo::super_api::ProcessRegistry::default());

        for sub in USER_DIRS {
            let dir = paths.drivers_dir().join(sub);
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
                let fs_root = Some(paths.root().to_path_buf());
                match Driver::load(
                    &source,
                    http.clone(),
                    fs_root,
                    calls.clone(),
                    processes.clone(),
                    sub,
                    file.clone(),
                ) {
                    Ok(driver) => {
                        // Dedupe por (pasta, id): pares find/load com o
                        // mesmo id (download + load do mesmo provedor)
                        // coexistem de propósito.
                        if let Some(existing) = drivers
                            .iter_mut()
                            .find(|item| item.subdir == driver.subdir && item.id == driver.id)
                        {
                            *existing = driver;
                        } else {
                            drivers.push(driver);
                        }
                    }
                    Err(err) => {
                        crate::logging::error(crate::languages::tr_default(
                            crate::languages::Text::CoreLogDriverIgnored,
                            &[
                                ("path", file.display().to_string()),
                                ("error", err.to_string()),
                            ],
                        ));
                    }
                }
            }
        }

        // Expõe ao registro só as funções exportadas de quem declara
        // a capacidade `register` no meta (qualquer pasta, `misc/` inclusa).
        for driver in &drivers {
            if !driver.can_use_register {
                continue;
            }
            for function in &driver.allowed_calls {
                if driver.has_function(function) {
                    calls.register(&driver.id, function, &driver.module);
                }
            }
        }

        Ok(Self {
            drivers,
            root: paths.root().to_path_buf(),
            last_routine_run: RefCell::new(HashMap::new()),
        })
    }

    /// Roda as rotinas periódicas vencidas (`routine(ctx)` a cada
    /// `routine_sleep_time` do meta; a primeira vez roda no primeiro tick).
    /// Chamado no tick da GUI. Erro de uma rotina é logado e não
    /// derruba as demais. Retorna quantas rodaram.
    pub fn run_due_routines(&self) -> usize {
        let now = Instant::now();
        let mut ran = 0usize;
        for driver in &self.drivers {
            if !driver.is_routine || !driver.has_function("routine") {
                continue;
            }
            let interval = std::time::Duration::from_millis(
                driver
                    .routine_sleep_time
                    .unwrap_or(DEFAULT_ROUTINE_INTERVAL_MS),
            );
            let due = {
                let last = self.last_routine_run.borrow();
                last.get(&driver.id)
                    .is_none_or(|t| now.duration_since(*t) >= interval)
            };
            if !due {
                continue;
            }
            match driver.call("routine", routine_ctx(&self.root)) {
                Ok(_) => ran += 1,
                Err(err) => {
                    crate::logging::error(crate::languages::tr_default(
                        crate::languages::Text::CoreLogRoutineFailed,
                        &[("id", driver.id.clone()), ("error", err.to_string())],
                    ));
                }
            }
            self.last_routine_run
                .borrow_mut()
                .insert(driver.id.clone(), now);
        }
        ran
    }

    /// Iteração genérica com predicado (callback): os seletores
    /// de domínio são isto com filtros compostos — ex.
    /// `iter_where(|d| !d.has_capability("module"))` pro domínio,
    /// `|d| d.is_domain_driver() && d.has_capability(cap)` por papel.
    pub fn iter_where<F>(&self, keep: F) -> Vec<&Driver>
    where
        F: Fn(&Driver) -> bool,
    {
        self.drivers.iter().filter(|driver| keep(driver)).collect()
    }

    pub fn by_id(&self, id: &str) -> Option<&Driver> {
        self.drivers.iter().find(|driver| driver.id == id)
    }

    /// Driver pelo par (id, capacidade) — p/ parear download/load do
    /// mesmo provedor em pastas distintas sem conhecer nomes.
    pub fn by_id_and_capability(&self, id: &str, capability: &str) -> Option<&Driver> {
        self.drivers.iter().find(|driver| {
            driver.is_domain_driver() && driver.id == id && driver.has_capability(capability)
        })
    }

    /// Par de load de um runtime: driver da pasta `load` com capacidade
    /// `runtime` do mesmo id do download; sem par por id, o marcado
    /// `default = true` no meta (o runner genérico).
    pub fn java_load_driver(&self, download_id: &str) -> Option<&Driver> {
        self.iter_where(|driver| {
            driver.is_domain_driver()
                && driver.subdir == "load"
                && driver.has_capability("runtime")
                && driver.id == download_id
        })
        .into_iter()
        .next()
        .or_else(|| {
            self.iter_where(|driver| {
                driver.is_domain_driver()
                    && driver.subdir == "load"
                    && driver.has_capability("runtime")
                    && driver.is_default
            })
            .into_iter()
            .next()
        })
    }

    /// Detector genérico de JVM: driver `load` com capacidade
    /// `runtime`, `default = true` no meta e função `java_exe`.
    pub fn default_java_detector(&self) -> Option<&Driver> {
        self.iter_where(|driver| {
            driver.is_domain_driver()
                && driver.subdir == "load"
                && driver.has_capability("runtime")
                && driver.is_default
                && driver.has_function("java_exe")
        })
        .into_iter()
        .next()
    }

    /// Drivers de domínio com a capacidade dada: filtro genérico
    /// `c != "module"` + a capacidade do papel. Quem tem `module`
    /// (inclusive tudo de `misc/`, carimbado no loader) fica fora:
    /// ali é código qualquer/lib, só acessível pelo registro,
    /// por `meta.id` específico.
    pub fn with_capability(&self, capability: &str) -> Vec<&Driver> {
        self.iter_where(|driver| driver.is_domain_driver() && driver.has_capability(capability))
    }

    pub fn first_with_capability(&self, capability: &str) -> Option<&Driver> {
        self.iter_where(|driver| driver.is_domain_driver() && driver.has_capability(capability))
            .into_iter()
            .next()
    }

    /// Infos p/ a UI de domínio (listas de fontes/loaders):
    /// `module` não aparece — código de módulo não é driver de domínio.
    pub fn infos(&self) -> Vec<DriverInfo> {
        self.iter_where(|driver| driver.is_domain_driver())
            .into_iter()
            .map(Driver::info)
            .collect()
    }
}

/// Boot: chama os `start_on_boot` dos roots aceitos que declaram
/// `start_on_boot = true` no meta (o `boot.f` shipped incluso) —
/// **sem ordem definida**, depois da semeadura. Erro de um é logado
/// e não derruba o boot. Retorna quantos rodaram.
pub fn run_routines_boot(paths: &Paths) -> usize {
    let Ok(registry) = DriverRegistry::load(paths, crate::http::default_client()) else {
        return 0;
    };
    let mut ran = 0usize;
    for driver in &registry.drivers {
        if !driver.start_on_boot || !driver.has_function("start_on_boot") {
            continue;
        }
        match driver.call("start_on_boot", routine_ctx(paths.root())) {
            Ok(_) => ran += 1,
            Err(err) => {
                crate::logging::error(crate::languages::tr_default(
                    crate::languages::Text::CoreLogBootRoutineFailed,
                    &[("id", driver.id.clone()), ("error", err.to_string())],
                ));
            }
        }
    }
    ran
}

/// Boot: escreve os arquivos default desta versão do executável onde ainda
/// não existirem (nunca sobrescreve os do usuário). Retorna quantos criou.
pub fn ensure_default_drivers(paths: &Paths) -> Result<usize> {
    write_default_drivers(paths, false)
}

/// Configurações: **força** a recriação dos drivers padrão, sobrescrevendo
/// os arquivos shipped em `<raiz>/drivers/`. Drivers extras do usuário
/// (arquivos com outros nomes) não são tocados. Retorna quantos reescreveu.
pub fn force_default_drivers(paths: &Paths) -> Result<usize> {
    write_default_drivers(paths, true)
}

fn write_default_drivers(paths: &Paths, overwrite: bool) -> Result<usize> {
    let mut written = 0usize;
    for (subdir, filename, contents) in DEFAULT_FILES {
        let dest = paths.drivers_dir().join(subdir).join(filename);
        if dest.exists() && !overwrite {
            continue;
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| FogueiraError::io(parent, e))?;
        }
        std::fs::write(&dest, contents).map_err(|e| FogueiraError::io(&dest, e))?;
        written += 1;
    }
    // `misc/` não tem arquivo shipped: a pasta nasce vazia (libs do
    // usuário/da comunidade vivem ali, fora da seleção de domínio).
    let misc = paths.drivers_dir().join("misc");
    std::fs::create_dir_all(&misc).map_err(|e| FogueiraError::io(&misc, e))?;
    Ok(written)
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

#[cfg(test)]
mod tests;
