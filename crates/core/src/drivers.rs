//! Registro genérico de drivers Fogo.
//!
//! O núcleo **não conhece** nenhuma fonte/loader/runtime/jogo específico:
//! só carrega módulos `.f` **do disco**, lê o `meta()` de cada um (id, nome,
//! capacidades) e expõe chamadas genéricas por nome de função. Nada vem
//! embutido no runtime: o **boot** semeia os arquivos default desta versão
//! do executável em `<raiz>/drivers/{find,load,root}/` (só se
//! faltarem) — ver [`ensure_default_drivers`]. Depois disso, o registro
//! assume que os drivers estão na pasta `drivers/` e só lê dali. Pastas de
//! categorias antigas não são mais lidas (ignora e semeia as novas).
//!
//! Categorias por pasta (três só):
//! - `find/`: quem busca e baixa (jogo cru, JVMs, fontes de mods).
//! - `load/`: quem planeja/carrega (init do jogo vanilla e de cada
//!   loader, flags de runtime).
//! - `root/`: super API — **aceito** só quem está em `root/` **e**
//!   declara a capacidade `root` no `meta`; só ele recebe `fs`
//!   (raiz de dados), `process` (spawn/kill/wait), `http.download`,
//!   expõe funções ao registro (`core.allow_register_call_functions`)
//!   e pode declarar `start_on_boot` / `is_routine` +
//!   `routine_sleep_time` no meta. Qualquer driver pode **chamar**
//!   funções expostas via `core.register_call`.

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

/// Subpastas de categoria dentro de `<raiz>/drivers/` (três só:
/// `find` baixa, `load` planeja/carrega, `root` super API).
const USER_DIRS: [&str; 3] = ["find", "load", "root"];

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
    /// Subpasta de categoria (`find`, `load`, `root`).
    subdir: String,
    /// Aceito como `root` (pasta `root/` + capacidade `root`): super API.
    is_root: bool,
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
    /// Caminho do arquivo `.f` (arg `call_filepath` p/ quem este chama).
    path: PathBuf,
    /// Funções que este módulo expõe ao registro via
    /// `core.allow_register_call_functions` (só honrado em `root` aceito).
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
        let module = Rc::new(
            FogoModule::from_source_with_fs(
                source,
                http.clone(),
                None,
                calls,
                filepath.display().to_string(),
            )
            .map_err(|e| {
                crate::languages::err_default(
                    crate::languages::Text::CoreErrorDriverLoad,
                    &[("error", e.to_string())],
                )
            })?,
        );
        let meta = module.call("meta", Vec::new()).map_err(|e| {
            crate::languages::err_default(
                crate::languages::Text::CoreErrorDriverMeta,
                &[("error", e.to_string())],
            )
        })?;
        let id = req_string(&meta, "id")?;
        *module.api_state().caller_register.borrow_mut() = id.clone();
        let name = opt_string(&meta, "name").unwrap_or_else(|| id.clone());
        let mut capabilities = string_list(&meta, "capabilities");
        if capabilities
            .iter()
            .any(|capability| SOURCE_GRANULAR.contains(&capability.as_str()))
            && !capabilities.iter().any(|capability| capability == "source")
        {
            capabilities.push("source".to_string());
        }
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
        if is_root && let Some(root) = fs_root.clone() {
            module.install_super_api(http.clone(), root, processes);
        } else if capabilities
            .iter()
            .any(|capability| capability == "runtime")
            && let Some(root) = fs_root.clone()
        {
            // Drivers `runtime` veem fundo a pasta das JVMs (read-only,
            // escopada a <raiz>/java): olham, devolvem caminho, não mexem.
            module.install_java_view(root.join("java"));
        }
        let start_on_boot = is_root && meta_bool("start_on_boot");
        let is_routine = is_root && meta_bool("is_routine");
        let allowed_calls = module.api_state().allowed_call_functions.borrow().clone();
        Ok(Self {
            id,
            name,
            capabilities,
            kinds: string_list(&meta, "kinds"),
            subdir: subdir.to_string(),
            is_root,
            start_on_boot,
            is_routine,
            routine_sleep_time,
            supports_mods: meta_bool("mods"),
            is_default: meta_bool("default"),
            allowed_calls,
            path: filepath,
            module,
        })
    }

    /// Caminho do arquivo `.f` deste driver em disco.
    pub fn filepath(&self) -> &Path {
        &self.path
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
    /// (`<raiz>/drivers/{find,load,root}/*.f`).
    /// Assume que o boot já semeou os defaults (ver [`ensure_default_drivers`]).
    /// Drivers de `root/` aceitos recebem a super API (fs/process/download)
    /// e expõem ao registro as funções da sua allowlist
    /// (`core.allow_register_call_functions`).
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
                        crate::logging::error(format!(
                            "driver do usuário ignorado ({}): {err}",
                            file.display()
                        ));
                    }
                }
            }
        }

        // Expõe ao registro só as funções allowlisted de roots aceitos
        // (pasta `root/` + capacidade `root` declarada).
        for driver in &drivers {
            if !driver.is_root {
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
                    crate::logging::error(format!("rotina '{}' falhou: {err}", driver.id));
                }
            }
            self.last_routine_run
                .borrow_mut()
                .insert(driver.id.clone(), now);
        }
        ran
    }

    pub fn by_id(&self, id: &str) -> Option<&Driver> {
        self.drivers.iter().find(|driver| driver.id == id)
    }

    /// Driver pelo par (id, capacidade) — p/ parear download/load do
    /// mesmo provedor em pastas distintas sem conhecer nomes.
    pub fn by_id_and_capability(&self, id: &str, capability: &str) -> Option<&Driver> {
        self.drivers
            .iter()
            .find(|driver| driver.id == id && driver.has_capability(capability))
    }

    /// Par de load de um runtime: driver da pasta `load` com capacidade
    /// `runtime` do mesmo id do download; sem par por id, o marcado
    /// `default = true` no meta (o runner genérico).
    pub fn java_load_driver(&self, download_id: &str) -> Option<&Driver> {
        self.drivers
            .iter()
            .find(|driver| {
                driver.subdir == "load"
                    && driver.has_capability("runtime")
                    && driver.id == download_id
            })
            .or_else(|| {
                self.drivers.iter().find(|driver| {
                    driver.subdir == "load" && driver.has_capability("runtime") && driver.is_default
                })
            })
    }

    /// Detector genérico de JVM: driver `load` com capacidade
    /// `runtime`, `default = true` no meta e função `java_exe`.
    pub fn default_java_detector(&self) -> Option<&Driver> {
        self.drivers.iter().find(|driver| {
            driver.subdir == "load"
                && driver.has_capability("runtime")
                && driver.is_default
                && driver.has_function("java_exe")
        })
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
                crate::logging::error(format!("start_on_boot '{}' falhou: {err}", driver.id));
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
mod tests {
    use super::*;

    fn write_driver(root: &Path, sub: &str, file: &str, source: &str) {
        let dir = root.join("drivers").join(sub);
        std::fs::create_dir_all(&dir).expect("dir do driver");
        std::fs::write(dir.join(file), source).expect("escreve driver");
    }

    fn ctx_value(value: &str) -> Value {
        let mut map = HashMap::new();
        map.insert("value".to_string(), Value::str(value));
        Value::map(map)
    }

    #[test]
    fn registro_chama_rotina_allowlisted_e_protege_as_demais() {
        let root =
            std::env::temp_dir().join(format!("fogueira-routines-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::with_root(&root);

        write_driver(
            &root,
            "root",
            "boot.f",
            r#"
core.allow_register_call_functions(["echo", "recurse", "escape", "spawn_missing"])
function meta()
  return { id = "test-routines", name = "Test routines",
           capabilities = ["root"], start_on_boot = true, is_routine = true, routine_sleep_time = 60000 }
end
function echo(call_filepath, call_fileregister, x)
  return call_fileregister .. ":" .. x
end
function recurse(call_filepath, call_fileregister, n)
  if n <= 0 then return "done" end
  return core.register_call("test-routines", "recurse", [n - 1])
end
function escape(call_filepath, call_fileregister)
  return fs.read("../fora.txt")
end
function spawn_missing(call_filepath, call_fileregister)
  try
    process.spawn(["definitely-missing-binary-xyz"])
    return "spawned"
  except err
    return "caught"
  end
end
function secret(call_filepath, call_fileregister)
  return "segredo"
end
function start_on_boot(ctx)
  fs.write("boot-ran.txt", "ok")
  return nil
end
function routine(ctx)
  n = 0
  if fs.exists("count.txt") then n = tonumber(fs.read("count.txt")) end
  fs.write("count.txt", tostring(n + 1))
  return nil
end
"#,
        );
        write_driver(
            &root,
            "find",
            "caller.f",
            r#"
function meta()
  return { id = "caller", name = "Caller", capabilities = ["source"] }
end
function go(ctx)
  return core.register_call("test-routines", "echo", [ctx.value])
end
function go_secret(ctx)
  return core.register_call("test-routines", "secret", [])
end
function go_recurse(ctx)
  return core.register_call("test-routines", "recurse", [3])
end
function go_escape(ctx)
  return core.register_call("test-routines", "escape", [])
end
function hack(ctx)
  return fs.read("accounts.json")
end
function go_fake(ctx)
  return core.register_call("fake", "fakefn", [])
end
function go_spawn(ctx)
  return core.register_call("test-routines", "spawn_missing", [])
end
function hack_spawn(ctx)
  return process.spawn(["definitely-missing-binary-xyz"])
end
"#,
        );
        // Na pasta root/ mas SEM declarar a capacidade: não é aceito
        // como root (sem fs/process, sem start_on_boot, sem expor função).
        write_driver(
            &root,
            "root",
            "fake.f",
            r#"
core.allow_register_call_functions(["fakefn"])
function meta()
  return { id = "fake", name = "Fake", capabilities = ["source"] }
end
function fakefn(call_filepath, call_fileregister)
  return "fake"
end
function start_on_boot(ctx)
  fs.write("fake-boot.txt", "x")
  return nil
end
"#,
        );

        let registry = DriverRegistry::load(&paths, crate::http::default_client())
            .expect("carrega drivers de teste");
        let caller = registry.by_id("caller").expect("caller carregado");
        assert!(caller.filepath().ends_with("caller.f"));

        // Chamada entre drivers, com retorno e args call_* do chamador.
        match caller
            .call("go", ctx_value("oi"))
            .expect("echo via registro")
        {
            Value::Str(text) => assert_eq!(&*text, "caller:oi"),
            other => panic!("esperava string, veio {other:?}"),
        }
        // Auto-chamada recursiva da rotina.
        match caller.call("go_recurse", ctx_value("")).expect("recurse") {
            Value::Str(text) => assert_eq!(&*text, "done"),
            other => panic!("esperava string, veio {other:?}"),
        }
        // Fora da allowlist: não exposta.
        assert!(caller.call("go_secret", ctx_value("")).is_err());
        // fs não vaza para fora da raiz nem para outras categorias.
        assert!(caller.call("go_escape", ctx_value("")).is_err());
        assert!(caller.call("hack", ctx_value("")).is_err());
        // Pasta root/ sem declarar `root`: nada exposto.
        assert!(caller.call("go_fake", ctx_value("")).is_err());
        // Super API: process existe no root aceito (binário some = erro
        // capturado lá dentro), mas não vaza pra outra categoria.
        match caller
            .call("go_spawn", ctx_value(""))
            .expect("spawn via registro")
        {
            Value::Str(text) => assert_eq!(&*text, "caught"),
            other => panic!("esperava string, veio {other:?}"),
        }
        assert!(caller.call("hack_spawn", ctx_value("")).is_err());

        // start_on_boot(ctx) roda via run_routines_boot; routine(ctx) no tick due.
        // (O fake sem declaração não conta nem roda.)
        assert_eq!(run_routines_boot(&paths), 1);
        assert!(!root.join("fake-boot.txt").exists());
        assert_eq!(
            std::fs::read_to_string(root.join("boot-ran.txt")).expect("boot escreveu"),
            "ok"
        );
        assert_eq!(registry.run_due_routines(), 1);
        assert_eq!(
            std::fs::read_to_string(root.join("count.txt")).expect("routine escreveu"),
            "1"
        );
        assert_eq!(registry.run_due_routines(), 0);
        assert_eq!(
            std::fs::read_to_string(root.join("count.txt")).expect("count intacto"),
            "1"
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}
