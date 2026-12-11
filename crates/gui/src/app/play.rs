use std::path::PathBuf;

use super::{App, InstallEvent, Poll, poll};
use fogueira_core::http::default_client;
use fogueira_core::languages::{Text, tr, tr_repl};
use fogueira_core::minecraft::launch::default_java;
use fogueira_core::minecraft::{
    build_launch, ensure_natives_installed, ensure_version_installed, spawn,
};

impl App {
    pub(crate) fn play_selected(&mut self) {
        if self.handle.is_some() {
            let message = self.tr(Text::MsgGameRunning);
            self.say(message);
            return;
        }
        if self.install_rx.is_some() {
            let message = self.tr(Text::MsgInstallInProgress);
            self.say(message);
            return;
        }
        let Some(instance) = self.selected_instance() else {
            let message = self.tr(Text::MsgSelectInstance);
            self.say(message);
            return;
        };
        let Some(account) = self.ensure_account() else {
            let message = self.tr(Text::MsgNoUserToPlay);
            self.say(message);
            return;
        };
        let paths = self.paths.clone();
        let texts = self.texts.clone();
        let java_override = self.settings.java_override.clone();
        let java_provider = self.settings.java_provider.clone();
        let generation = self.next_gen();
        self.install_gen = generation;
        let (tx, rx) = std::sync::mpsc::channel();
        self.install_rx = Some(rx);
        self.status = self.tr_repl(
            Text::AppPlayInstallingVersion,
            &[("version", instance.game_version.clone())],
        );
        std::thread::spawn(move || {
            let progress = |message: String| {
                let _ = tx.send(InstallEvent::Progress(generation, message));
            };
            let fail = |message: String| {
                let _ = tx.send(InstallEvent::Done(generation, Err(message)));
            };
            let http = default_client();
            progress(tr_repl(
                Text::AppPlayInstallingVersion,
                &texts,
                &[("version", instance.game_version.clone())],
            ));
            let installed = match ensure_version_installed(
                &paths,
                &instance,
                &http,
                &instance.game_version,
                &progress,
            ) {
                Ok(installed) => installed,
                Err(err) => {
                    fail(tr_repl(
                        Text::MsgInstallVersionFailed,
                        &texts,
                        &[("error", err.to_string())],
                    ));
                    return;
                }
            };
            progress(tr(Text::MsgVersionInstalled, &texts).to_string());
            if let Err(err) =
                ensure_natives_installed(&paths, &instance, &installed, &http, &progress)
            {
                fail(tr_repl(
                    Text::MsgInstallNativesFailed,
                    &texts,
                    &[("error", err.to_string())],
                ));
                return;
            }
            progress(tr(Text::MsgNativesInstalled, &texts).to_string());
            let mut chosen_major = instance.java_major_override.or(installed.plan.java_major);
            let mut java = match &instance.java_path {
                Some(path) => PathBuf::from(path),
                None => match &java_override {
                    Some(path) => PathBuf::from(path),
                    None => {
                        // Major vem dos drivers (override da instância ou
                        // plano de download); sem declaração, usa a JVM do
                        // sistema — o Rust não fixa major nenhum.
                        let major = chosen_major;
                        match major {
                            Some(major) => {
                                progress(tr_repl(
                                    Text::MsgJavaSearching,
                                    &texts,
                                    &[("major", major.to_string())],
                                ));
                                match fogueira_core::java::ensure_java(
                                    &paths,
                                    &http,
                                    major,
                                    java_provider.as_deref(),
                                ) {
                                    Ok(path) => path,
                                    Err(err) => {
                                        progress(tr_repl(
                                            Text::MsgJavaFallback,
                                            &texts,
                                            &[("error", err.to_string())],
                                        ));
                                        default_java()
                                    }
                                }
                            }
                            None => {
                                progress(tr_repl(
                                    Text::MsgJavaFallback,
                                    &texts,
                                    &[(
                                        "error",
                                        tr(Text::CoreErrorJavaMajorMissing, &texts).to_string(),
                                    )],
                                ));
                                default_java()
                            }
                        }
                    }
                },
            };
            // Loader efetivo: o escolhido na instância ou, sem escolha,
            // o `load` marcado `default` no meta (init vanilla). Sempre
            // há plano de init — quem emite args é o loader, nunca o
            // download do jogo.
            let loader_plan = {
                let registry =
                    match fogueira_core::drivers::DriverRegistry::load(&paths, http.clone()) {
                        Ok(registry) => registry,
                        Err(err) => {
                            fail(tr_repl(
                                Text::MsgLoadDriversFailed,
                                &texts,
                                &[("error", err.to_string())],
                            ));
                            return;
                        }
                    };
                let effective_kind = if instance.loader.kind.is_empty() {
                    registry
                        .infos()
                        .iter()
                        .find(|info| {
                            info.is_default && info.capabilities.iter().any(|cap| cap == "loader")
                        })
                        .map(|info| info.id.clone())
                        .unwrap_or_default()
                } else {
                    instance.loader.kind.clone()
                };
                let Some(driver) = registry.by_id_and_capability(&effective_kind, "loader") else {
                    fail(tr_repl(
                        Text::MsgLoaderDriverMissing,
                        &texts,
                        &[("kind", effective_kind.clone())],
                    ));
                    return;
                };
                let loader = fogueira_core::loaders::FogoLoader::new(driver);
                // Sem versão escolhida, o driver decide (ctx vazio é
                // válido: loader usa o que precisar do game_version).
                let loader_version = instance.loader.version.as_deref().unwrap_or_default();
                progress(tr_repl(
                    Text::MsgLoaderPlanLoading,
                    &texts,
                    &[("label", driver.name.clone())],
                ));
                match loader.plan(&instance.game_version, loader_version) {
                    Ok(plan) => {
                        // O plano do loader pode exigir Java mais novo que o
                        // jogo: resolve a JVM efetiva ANTES de rodar os
                        // processors, com a mesma prioridade usada nas flags
                        // (override da instância → loader → jogo).
                        let loader_major = instance
                            .java_major_override
                            .or(plan.java_major)
                            .or(installed.plan.java_major);
                        if loader_major != chosen_major {
                            chosen_major = loader_major;
                            if instance.java_path.is_none()
                                && java_override.is_none()
                                && let Some(major) = loader_major
                            {
                                progress(tr_repl(
                                    Text::MsgJavaSearching,
                                    &texts,
                                    &[("major", major.to_string())],
                                ));
                                java = match fogueira_core::java::ensure_java(
                                    &paths,
                                    &http,
                                    major,
                                    java_provider.as_deref(),
                                ) {
                                    Ok(path) => path,
                                    Err(err) => {
                                        progress(tr_repl(
                                            Text::MsgJavaFallback,
                                            &texts,
                                            &[("error", err.to_string())],
                                        ));
                                        default_java()
                                    }
                                };
                            }
                        }
                        let client_jar = installed.client_jar.clone().unwrap_or_default();
                        progress(tr(Text::MsgLoaderInstalling, &texts).to_string());
                        match fogueira_core::loaders::plan::ensure_loader_installed(
                            &paths,
                            &instance,
                            &http,
                            &plan,
                            &java,
                            &client_jar,
                            &progress,
                        ) {
                            Ok(()) => Some(plan),
                            Err(err) => {
                                fail(tr_repl(
                                    Text::MsgLoaderInstallFailed,
                                    &texts,
                                    &[("error", err.to_string())],
                                ));
                                return;
                            }
                        }
                    }
                    Err(err) => {
                        fail(tr_repl(
                            Text::MsgLoaderPlanFailed,
                            &texts,
                            &[("error", err.to_string())],
                        ));
                        return;
                    }
                }
            };
            let major = chosen_major;
            // Nenhum argumento Java mora no Rust: as flags (heap incluso)
            // são literais do driver de runtime (`runtime_flags`); os
            // argumentos editados da instância vão depois deles. Sem
            // major declarado por driver nenhum, nenhuma flag extra.
            let mut jvm_args = match major {
                Some(major) => {
                    fogueira_core::java::java_flags(&paths, &http, java_provider.as_deref(), major)
                }
                None => Vec::new(),
            };
            jvm_args.extend(instance.java_args.iter().cloned());
            let spec = build_launch(
                &paths,
                &instance,
                &account,
                &installed,
                loader_plan.as_ref(),
                java,
                &jvm_args,
            );
            let _ = tx.send(InstallEvent::Done(generation, Ok(spec)));
        });
    }

    pub(crate) fn pump_console(&mut self) {
        // Cap por tick: inundação do jogo não pode travar a thread da
        // UI processando milhares de linhas de uma vez. O resto fica
        // em `pending_console_lines` e vai primeiro no próximo tick.
        const MAX_CONSOLE_LINES_PER_TICK: usize = 500;
        if !self.pending_console_lines.is_empty() {
            for _ in 0..MAX_CONSOLE_LINES_PER_TICK {
                let Some(line) = self.pending_console_lines.pop_front() else {
                    break;
                };
                self.log(line);
            }
            return;
        }
        let mut fresh: Vec<String> = Vec::new();
        let mut finished: Option<i32> = None;
        if let Some(handle) = &mut self.handle {
            fresh = handle.lines();
            finished = handle.try_wait();
            if finished.is_some() {
                fresh.extend(handle.lines());
            }
        }
        if fresh.len() > MAX_CONSOLE_LINES_PER_TICK {
            let mut iter = fresh.into_iter();
            for line in iter.by_ref().take(MAX_CONSOLE_LINES_PER_TICK) {
                self.log(line);
            }
            self.pending_console_lines.extend(iter);
            // Saída detectada fica para quando a fila esvaziar: o
            // `handle` continua vivo e o `try_wait` dos ticks
            // seguintes volta a reportar o mesmo código — a ordem
            // linha-a-linha se mantém.
            return;
        }
        for line in fresh {
            self.log(line);
        }
        if let Some(code) = finished {
            self.handle = None;
            let message = self.tr_repl(Text::MsgGameExited, &[("code", code.to_string())]);
            self.say(message);
        }
    }

    pub(crate) fn drain_install(&mut self) {
        let events: Vec<InstallEvent> = match &self.install_rx {
            Some(rx) => rx.try_iter().collect(),
            None => return,
        };
        let mut done: Option<Result<fogueira_core::minecraft::LaunchSpec, String>> = None;
        for event in events {
            match event {
                InstallEvent::Progress(event_gen, message) => {
                    if event_gen != self.install_gen {
                        continue;
                    }
                    self.status = message.clone();
                    self.log(message);
                }
                InstallEvent::Done(event_gen, result) => {
                    if event_gen != self.install_gen {
                        continue;
                    }
                    done = Some(result);
                }
            }
        }
        let Some(result) = done else {
            // Sem Done: se o remetente caiu (thread panickedou), limpar o
            // canal para destravar o próximo Jogar.
            let dead = matches!(
                match &self.install_rx {
                    Some(rx) => poll(rx),
                    None => Poll::Pending,
                },
                Poll::Dead
            );
            if dead {
                self.install_rx = None;
                let message = self.tr(Text::MsgJobLost);
                self.say(message);
            }
            return;
        };
        self.install_rx = None;
        match result {
            Ok(spec) => {
                self.log(self.tr_repl(
                    Text::MsgJavaPath,
                    &[("path", spec.program.display().to_string())],
                ));
                self.log(self.tr_repl(
                    Text::MsgLaunchCommand,
                    &[
                        ("program", spec.program.display().to_string()),
                        ("args", redacted_args(&spec.args)),
                    ],
                ));
                match spawn(&spec) {
                    Ok(handle) => {
                        self.handle = Some(handle);
                        let message = self.tr(Text::MsgPlaying);
                        self.say(message);
                    }
                    Err(err) => {
                        let message =
                            self.tr_repl(Text::MsgGameStartFailed, &[("error", err.to_string())]);
                        self.say(message);
                    }
                }
            }
            Err(message) => {
                self.status = message.clone();
                self.log(message);
            }
        }
    }
}

/// Args do comando de lançamento para o log, com qualquer valor de UUID
/// mascarado — o UUID do jogador nunca vai para o console nem para o
/// arquivo de log (o jogo recebe o valor real; só o registro é censurado).
fn redacted_args(args: &[String]) -> String {
    args.iter()
        .map(|arg| {
            if is_uuid_like(arg) {
                "••••••••-••••-••••-••••-••••••••••••".to_string()
            } else {
                arg.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_uuid_like(value: &str) -> bool {
    let bytes = value.as_bytes();
    let hyphenated = bytes.len() == 36
        && [8usize, 13, 18, 23].iter().all(|&i| bytes[i] == b'-')
        && bytes
            .iter()
            .enumerate()
            .all(|(i, b)| [8usize, 13, 18, 23].contains(&i) || b.is_ascii_hexdigit());
    let simple = bytes.len() == 32 && bytes.iter().all(|b| b.is_ascii_hexdigit());
    hyphenated || simple
}
