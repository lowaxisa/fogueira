//! Montagem do comando de lançamento vanilla e spawn do processo.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::accounts::Account;
use crate::error::{FogueiraError, Result};
use crate::instance::Instance;
use crate::paths::Paths;

use super::install::{InstalledVersion, maven_path_from_name};
use super::version_args;

#[derive(Debug, Clone)]
pub struct LaunchSpec {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub working_dir: PathBuf,
    pub classpath: Vec<PathBuf>,
}

pub struct LaunchHandle {
    child: Child,
    rx: Receiver<String>,
}

impl LaunchHandle {
    pub fn lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        while let Ok(line) = self.rx.try_recv() {
            out.push(line);
        }
        out
    }

    pub fn try_wait(&mut self) -> Option<i32> {
        match self.child.try_wait() {
            Ok(Some(status)) => Some(status.code().unwrap_or(-1)),
            _ => None,
        }
    }

    pub fn kill(&mut self) -> Result<()> {
        self.child.kill().map_err(|e| {
            crate::languages::err_default(
                crate::languages::Text::CoreErrorLaunchKill,
                &[("error", e.to_string())],
            )
        })?;
        Ok(())
    }
}

pub fn classpath_separator() -> &'static str {
    if cfg!(target_os = "windows") {
        ";"
    } else {
        ":"
    }
}

pub fn build_classpath(
    paths: &Paths,
    installed: &InstalledVersion,
    loader: Option<&crate::loaders::LoaderPlan>,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(jar) = &installed.client_jar {
        out.push(jar.clone());
    }
    for lib in &installed.plan.libraries {
        let Some(artifact) = &lib.artifact else {
            continue;
        };
        let rel = artifact
            .path
            .clone()
            .unwrap_or_else(|| maven_path_from_name(&lib.name));
        out.push(paths.libraries().join(rel));
    }
    if let Some(loader) = loader {
        for library in crate::loaders::plan::all_loader_libraries(loader, paths) {
            out.push(crate::loaders::plan::library_dest(paths, &library));
        }
    }
    out
}

fn substitute(template: &str, pairs: &[(&str, String)]) -> String {
    let mut result = template.to_string();
    for (key, value) in pairs {
        result = result.replace(key, value);
    }
    result
}

pub fn build_launch(
    paths: &Paths,
    instance: &Instance,
    account: &Account,
    installed: &InstalledVersion,
    loader: Option<&crate::loaders::LoaderPlan>,
    java: PathBuf,
    // Flags extras já resolvidas pelo chamador: literais do driver de
    // runtime (`runtime_flags`, heap incluso, sem substituição no Rust)
    // seguidas dos `java_args` da instância. O núcleo só insere
    // verbatim — não fixa nenhuma flag.
    extra_jvm_args: &[String],
) -> LaunchSpec {
    let plan = &installed.plan;
    let game_dir = instance.game_dir(paths);
    let natives_dir = game_dir.join("natives");
    let classpath = build_classpath(paths, installed, loader);
    let classpath_joined = classpath
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(classpath_separator());

    let mut args: Vec<String> = Vec::new();
    // Loader que troca a main class herda a versão base: seus args (jogo e
    // JVM) precisam entrar junto, filtrados por rules. O vanilla declara a
    // mesma main e já emite tudo, então não duplica.
    let needs_base = loader.is_some_and(|loader| loader.inherits_from.is_some())
        && loader.and_then(|loader| loader.main_class.as_deref()) != plan.main_class.as_deref();
    let base = match (needs_base, installed.plan.version_json.as_ref()) {
        (true, Some(json)) => {
            version_args::read_base_args(json, plan.main_class.as_deref().unwrap_or_default())
        }
        _ => version_args::BaseLaunchArgs::default(),
    };
    let loader_jvm: &[String] = loader
        .map(|loader| loader.jvm_args.as_slice())
        .unwrap_or(&[]);
    // Ordem JVM: opções do driver do jogo, flags de runtime/instância
    // e os args do loader — que terminam em `-cp ${classpath} <main>`
    // declarados pelo driver `load` (o núcleo só substitui os
    // placeholders do contrato, nunca monta o trio por conta própria).
    let subst_jvm = |arg: &String| {
        substitute(
            arg,
            &[
                ("${classpath}", classpath_joined.clone()),
                (
                    "${natives_directory}",
                    natives_dir.to_string_lossy().into_owned(),
                ),
                ("${launcher_name}", "fogueira".to_string()),
                ("${launcher_version}", env!("CARGO_PKG_VERSION").to_string()),
            ],
        )
    };
    for arg in plan.jvm_args.iter().chain(base.jvm.iter()) {
        args.push(subst_jvm(arg));
    }
    for flag in extra_jvm_args {
        args.push(flag.clone());
    }
    for arg in loader_jvm.iter() {
        args.push(subst_jvm(arg));
    }

    let assets_root = paths.assets().to_string_lossy().into_owned();
    let assets_index_name = plan
        .asset_index
        .as_ref()
        .map(|index| index.id.clone())
        .unwrap_or_else(|| plan.version_id.clone());
    let loader_game: &[String] = loader
        .map(|loader| loader.game_args.as_slice())
        .unwrap_or(&[]);
    // Só injeta a base se nenhum plano já trouxe os args de autenticação
    // (evita duplicar pares de argumentos do jogo).
    let already_has_auth = plan
        .game_args
        .iter()
        .chain(loader_game.iter())
        .any(|arg| arg.contains("${auth_player_name}"));
    let base_game: &[String] = if needs_base && !already_has_auth {
        &base.game
    } else {
        &[]
    };
    for arg in base_game
        .iter()
        .chain(plan.game_args.iter())
        .chain(loader_game.iter())
    {
        args.push(substitute(
            arg,
            &[
                ("${auth_player_name}", account.username.clone()),
                ("${version_name}", plan.version_id.clone()),
                ("${game_directory}", game_dir.to_string_lossy().into_owned()),
                ("${assets_root}", assets_root.clone()),
                ("${assets_index_name}", assets_index_name.clone()),
                ("${auth_uuid}", account.uuid()),
                ("${auth_access_token}", "offline-token".to_string()),
                ("${user_type}", "legacy".to_string()),
                ("${version_type}", "release".to_string()),
                ("${clientid}", String::new()),
                ("${auth_xuid}", String::new()),
            ],
        ));
    }

    LaunchSpec {
        program: java,
        args,
        working_dir: game_dir,
        classpath,
    }
}

pub fn ensure_natives_dir(spec: &LaunchSpec) -> Result<PathBuf> {
    let dir = spec.working_dir.join("natives");
    std::fs::create_dir_all(&dir).map_err(|e| FogueiraError::io(&dir, e))?;
    Ok(dir)
}

pub fn spawn(spec: &LaunchSpec) -> Result<LaunchHandle> {
    ensure_natives_dir(spec)?;
    let mut cmd = Command::new(&spec.program);
    crate::util::hide_console_window(&mut cmd);
    let mut child = cmd
        .args(&spec.args)
        .current_dir(&spec.working_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            crate::languages::err_default(
                crate::languages::Text::CoreErrorLaunchStart,
                &[
                    ("program", spec.program.display().to_string()),
                    ("error", e.to_string()),
                ],
            )
        })?;

    let (tx, rx): (Sender<String>, Receiver<String>) = channel();
    if let Some(stdout) = child.stdout.take() {
        let tx_out = tx.clone();
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines() {
                let line = line.unwrap_or_default();
                if tx_out
                    .send(crate::languages::tr_default(
                        crate::languages::Text::ConsoleOutLine,
                        &[("line", line)],
                    ))
                    .is_err()
                {
                    break;
                }
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let tx_err = tx.clone();
        std::thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines() {
                let line = line.unwrap_or_default();
                if tx_err
                    .send(crate::languages::tr_default(
                        crate::languages::Text::ConsoleErrLine,
                        &[("line", line)],
                    ))
                    .is_err()
                {
                    break;
                }
            }
        });
    }

    Ok(LaunchHandle { child, rx })
}

pub fn default_java() -> PathBuf {
    PathBuf::from("java")
}
