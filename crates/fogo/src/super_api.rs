//! Super API dos drivers `root` (só instalada em root aceito):
//! `process.spawn/kill/wait` e `http.download`. Extraído da stdlib
//! pra manter cada arquivo com uma responsabilidade (RULES.md).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::fs_api::{fs_path_arg, fs_resolve};
use super::interp::{Env, env_define, env_get};
use super::stdlib::{arg, as_string, err, native};
use super::value::Value;
use fogueira_base::http::HttpClient;
use fogueira_base::languages::{Text, tr_default};

/// Registro de processos spawnados via super API (categoria `root`):
/// handle opaco (`proc-N`) -> processo filho vivo.
#[derive(Debug, Default)]
pub struct ProcessRegistry {
    pub children: std::cell::RefCell<std::collections::HashMap<String, std::process::Child>>,
    pub next: std::cell::Cell<u64>,
}

/// Instala o namespace `process` (spawn/kill/wait) — super API, só
/// para drivers `root` aceitos. `cwd` relativo à raiz de dados.
pub fn install_process(globals: &Env, registry: Rc<ProcessRegistry>, root: PathBuf) {
    let spawn_registry = registry.clone();
    let spawn_root = root.clone();
    let spawn = native(move |args| {
        let argv_value = arg(&args, 0, "process.spawn")?;
        let Value::List(items) = argv_value else {
            return Err(err(tr_default(Text::CoreErrorFogoSpawnNotList, &[])));
        };
        let argv: Vec<String> = items
            .borrow()
            .iter()
            .map(|item| as_string(item, "process.spawn"))
            .collect::<Result<_, _>>()?;
        let Some(program) = argv.first() else {
            return Err(err(tr_default(Text::CoreErrorFogoSpawnEmptyArgv, &[])));
        };
        let cwd = match args.get(1) {
            Some(Value::Str(rel)) => fs_resolve(&spawn_root, rel)?,
            _ => spawn_root.clone(),
        };
        let program_path = if Path::new(program).is_absolute() {
            PathBuf::from(program)
        } else if program.contains(['/', '\\']) {
            cwd.join(program)
        } else {
            // Nome puro: deixa o SO resolver pelo PATH.
            PathBuf::from(program)
        };
        let mut cmd = std::process::Command::new(&program_path);
        cmd.args(&argv[1..])
            .current_dir(&cwd)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        fogueira_base::util::hide_console_window(&mut cmd);
        let child = cmd.spawn().map_err(|e| {
            err(tr_default(
                Text::CoreErrorFogoProcessSpawn,
                &[("error", e.to_string())],
            ))
        })?;
        let id = spawn_registry.next.get() + 1;
        spawn_registry.next.set(id);
        let handle = format!("proc-{id}");
        spawn_registry
            .children
            .borrow_mut()
            .insert(handle.clone(), child);
        Ok(Value::str(handle))
    });
    let kill_registry = registry.clone();
    let kill = native(move |args| {
        let handle = as_string(arg(&args, 0, "process.kill")?, "process.kill")?;
        let mut children = kill_registry.children.borrow_mut();
        match children.get_mut(&handle) {
            Some(child) => {
                child.kill().map_err(|e| {
                    err(tr_default(
                        Text::CoreErrorFogoProcessKill,
                        &[("error", e.to_string())],
                    ))
                })?;
                let _ = child.wait();
                children.remove(&handle);
                Ok(Value::Bool(true))
            }
            None => Err(err(tr_default(
                Text::CoreErrorFogoUnknownProcessHandle,
                &[
                    ("ctx", "process.kill".to_string()),
                    ("handle", handle.clone()),
                ],
            ))),
        }
    });
    let wait_registry = registry;
    let wait = native(move |args| {
        let handle = as_string(arg(&args, 0, "process.wait")?, "process.wait")?;
        let mut child = wait_registry
            .children
            .borrow_mut()
            .remove(&handle)
            .ok_or_else(|| {
                err(tr_default(
                    Text::CoreErrorFogoUnknownProcessHandle,
                    &[
                        ("ctx", "process.wait".to_string()),
                        ("handle", handle.clone()),
                    ],
                ))
            })?;
        let status = child.wait().map_err(|e| {
            err(tr_default(
                Text::CoreErrorFogoProcessWait,
                &[("error", e.to_string())],
            ))
        })?;
        Ok(Value::Number(status.code().unwrap_or(-1) as f64))
    });
    let mut map = HashMap::new();
    map.insert("spawn".to_string(), spawn);
    map.insert("kill".to_string(), kill);
    map.insert("wait".to_string(), wait);
    env_define(globals, "process", Value::map(map));
}

/// Adiciona `http.download(url, destino, sha1?)` ao namespace `http`
/// — super API, só para drivers `root` aceitos (independe da
/// capacidade `network`: sem ela, o namespace nasce só com
/// `download`). Destino relativo à raiz de dados (cria pastas),
/// hash conferido se dado.
pub fn install_http_download(globals: &Env, http: Rc<dyn HttpClient>, root: PathBuf) {
    if env_get(globals, "http").is_none() {
        env_define(globals, "http", Value::map(HashMap::new()));
    }
    let Some(Value::Map(map)) = env_get(globals, "http") else {
        return;
    };
    let download = native(move |args| {
        let url = as_string(arg(&args, 0, "http.download")?, "http.download")?;
        let dest = fs_path_arg(&root, &args, 1, "http.download")?;
        let sha1 = match args.get(2) {
            Some(Value::Str(text)) if !text.is_empty() => Some(text.clone()),
            _ => None,
        };
        fogueira_base::http::download_file(http.as_ref(), &url, &dest, sha1.as_deref()).map_err(
            |e| {
                err(tr_default(
                    Text::CoreErrorFogoHttpDownload,
                    &[("error", e.to_string())],
                ))
            },
        )?;
        Ok(Value::Bool(true))
    });
    map.borrow_mut().insert("download".to_string(), download);
}
