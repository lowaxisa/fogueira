use super::{App, ContentEvent, Poll, poll};
use fogueira_core::http::default_client;
use fogueira_core::languages::{Text, tr, tr_repl};
use fogueira_core::sources::{ContentKind, FogoSource, ModSource};

impl App {
    pub(crate) fn spawn_content_install(&mut self, version_id: &str) {
        if self.content_rx.is_some() {
            let message = self.tr(Text::MsgDownloadInProgress);
            self.log(message);
            return;
        }
        let Some(version) = self
            .explore_versions
            .iter()
            .find(|version| version.id == version_id)
            .cloned()
        else {
            let message = self.tr(Text::MsgVersionNotFound);
            self.log(message);
            return;
        };
        let Some(instance) = self.selected_instance() else {
            let message = self.tr(Text::MsgSelectInstanceInstances);
            self.log(message);
            return;
        };
        let kind = ContentKind::from_name(&self.explore_kind).unwrap_or_default();
        let owner = self.active_user.clone();
        let record_source = self.explore_source.clone();
        let record_project = self.explore_selected.clone();
        let record_kind = self.explore_kind.clone();
        let record_name = self
            .explore_results
            .iter()
            .find(|hit| Some(hit.id.as_str()) == self.explore_selected.as_deref())
            .map(|hit| hit.name.clone())
            .unwrap_or_default();
        let paths = self.paths.clone();
        let texts = self.texts.clone();
        let generation = self.next_gen();
        self.content_gen = generation;
        let (tx, rx) = std::sync::mpsc::channel();
        self.content_rx = Some(rx);
        std::thread::spawn(move || {
            let progress = |message: String| {
                let _ = tx.send(ContentEvent::Progress(generation, message));
            };
            let fail = |message: String| {
                let _ = tx.send(ContentEvent::Done(generation, Err(message)));
            };
            let http = default_client();
            let file = match version.primary_file().cloned() {
                Some(file) => file,
                None => {
                    fail(tr(Text::MsgVersionNoFile, &texts).to_string());
                    return;
                }
            };
            if kind == ContentKind::Modpack {
                let Some(owner) = owner else {
                    fail(tr(Text::MsgModpackNoUser, &texts).to_string());
                    return;
                };
                match fogueira_core::content::install_modpack(
                    &paths,
                    &owner,
                    &http,
                    &file.url,
                    file.sha1.as_deref(),
                    &version.name,
                    Some(record_source.as_str()),
                    &progress,
                ) {
                    Ok(installed) => {
                        let _ = tx.send(ContentEvent::Done(
                            generation,
                            Ok(tr_repl(
                                Text::MsgModpackInstalledInstance,
                                &texts,
                                &[
                                    ("name", installed.name.clone()),
                                    ("version", installed.game_version.clone()),
                                ],
                            )),
                        ));
                    }
                    Err(err) => fail(tr_repl(
                        Text::MsgInstallModpackFailed,
                        &texts,
                        &[("error", err.to_string())],
                    )),
                }
                return;
            }
            let registry = match fogueira_core::drivers::DriverRegistry::load(&paths, http.clone())
            {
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
            let driver = if instance.loader.is_default() {
                None
            } else {
                registry.by_id(&instance.loader.kind)
            };
            let loader = driver.map(fogueira_core::loaders::FogoLoader::new);
            let provenance = record_project.as_ref().map(|project_id| {
                fogueira_core::content::index::ContentEntry {
                    source: Some(record_source.clone()),
                    project_id: Some(project_id.clone()),
                    version_id: Some(version.id.clone()),
                    filename: file.filename.clone(),
                    sha1: file.sha1.clone(),
                    enabled: true,
                    kind: record_kind.clone(),
                    name: record_name.clone(),
                }
            });
            match fogueira_core::content::install_content_file(
                &paths,
                &instance,
                &http,
                loader.as_ref(),
                kind,
                &file,
                provenance.as_ref(),
                &progress,
            ) {
                Ok(dest) => {
                    let _ = tx.send(ContentEvent::Done(
                        generation,
                        Ok(tr_repl(
                            Text::MsgContentInstalled,
                            &texts,
                            &[("path", dest.display().to_string())],
                        )),
                    ));
                }
                Err(err) => fail(tr_repl(
                    Text::MsgInstallContentFailed,
                    &texts,
                    &[("error", err.to_string())],
                )),
            }
        });
    }

    pub(crate) fn drain_content(&mut self) {
        let events: Vec<ContentEvent> = match &self.content_rx {
            Some(rx) => rx.try_iter().collect(),
            None => return,
        };
        let mut done = false;
        for event in events {
            match event {
                ContentEvent::Progress(event_gen, message) => {
                    if event_gen != self.content_gen {
                        continue;
                    }
                    self.status = message.clone();
                    self.log(message);
                }
                ContentEvent::Done(event_gen, Ok(message)) => {
                    if event_gen != self.content_gen {
                        continue;
                    }
                    done = true;
                    self.status = message.clone();
                    self.log(message);
                    self.reload_instances();
                    // Lista exibida estava velha: recarrega (o scan dispara
                    // a nova checagem de atualizações no fim).
                    self.spawn_content_scan();
                }
                ContentEvent::Done(event_gen, Err(message)) => {
                    if event_gen != self.content_gen {
                        continue;
                    }
                    done = true;
                    self.status = message.clone();
                    self.log(message);
                }
            }
        }
        if done {
            self.content_rx = None;
            return;
        }
        let dead = matches!(
            match &self.content_rx {
                Some(rx) => poll(rx),
                None => Poll::Pending,
            },
            Poll::Dead
        );
        if dead {
            self.content_rx = None;
            let message = self.tr(Text::MsgJobLost);
            self.say(message);
        }
    }

    pub(crate) fn spawn_content_scan(&mut self) {
        // Scan novo substitui o anterior; o dreno confere a instância
        // capturada para nunca atribuir lista de outra instância.
        self.content_scan_rx = None;
        let Some(instance) = self.selected_instance() else {
            let message = self.tr(Text::MsgSelectInstanceForContent);
            self.log(message);
            return;
        };
        let generation = self.next_gen();
        self.content_scan_gen = generation;
        self.content_scan_instance = Some(instance.folder_name());
        let paths = self.paths.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.content_scan_rx = Some(rx);
        std::thread::spawn(move || {
            let http = default_client();
            let result =
                (|| -> Result<Vec<fogueira_core::content::scan::InstalledContent>, String> {
                    let registry = fogueira_core::drivers::DriverRegistry::load(&paths, http)
                        .map_err(|err| err.to_string())?;
                    let loader_paths = {
                        let driver = registry
                            .by_id(&instance.loader.kind)
                            .filter(|driver| driver.has_capability("loader"))
                            .or_else(|| {
                                registry
                                    .with_capability("loader")
                                    .into_iter()
                                    .find(|driver| driver.info().is_default)
                            });
                        match driver {
                            Some(driver) => fogueira_core::loaders::FogoLoader::new(driver)
                                .content_paths()
                                .map_err(|err| err.to_string())?,
                            None => {
                                return Err(fogueira_core::languages::tr_default(
                                    fogueira_core::languages::Text::CoreErrorNoLoaderDriver,
                                    &[],
                                ));
                            }
                        }
                    };
                    fogueira_core::content::scan::scan_installed(&paths, &instance, &loader_paths)
                        .map_err(|err| err.to_string())
                })();
            let _ = tx.send((generation, result));
        });
    }

    pub(crate) fn drain_content_scan(&mut self) {
        let polled = match &self.content_scan_rx {
            Some(rx) => poll(rx),
            None => return,
        };
        match polled {
            Poll::Pending => {}
            Poll::Dead => {
                self.content_scan_rx = None;
                self.content_scan_instance = None;
                let message = self.tr(Text::MsgJobLost);
                self.log(message);
            }
            Poll::Ready((generation, result)) => {
                let scanned_instance = self.content_scan_instance.take();
                self.content_scan_rx = None;
                if generation != self.content_scan_gen {
                    return;
                }
                let current_id = self
                    .selected_instance()
                    .map(|instance| instance.folder_name());
                if scanned_instance != current_id {
                    return;
                }
                match result {
                    Ok(list) => {
                        let count = list.len().to_string();
                        self.installed_content = list;
                        self.content_updates.clear();
                        self.log(self.tr_repl(Text::MsgContentLoaded, &[("count", count)]));
                        // Toda (re)montagem da lista checa atualizações em
                        // segundo plano — é aí que o botão Atualizar nasce.
                        self.spawn_content_update_check();
                    }
                    Err(err) => {
                        self.log(self.tr_repl(Text::MsgLoadContentFailed, &[("error", err)]));
                    }
                }
            }
        }
    }

    pub(crate) fn toggle_content(&mut self, key: &str) {
        let Some(item) = self
            .installed_content
            .iter()
            .find(|item| item.key() == key)
            .cloned()
        else {
            return;
        };
        let Some(instance) = self.selected_instance() else {
            return;
        };
        match fogueira_core::content::manage::toggle_content(&self.paths, &instance, &item) {
            Ok(enabled) => {
                let message = if enabled {
                    self.tr_repl(
                        Text::MsgContentActivated,
                        &[("name", item.display_name.clone())],
                    )
                } else {
                    self.tr_repl(
                        Text::MsgContentDeactivated,
                        &[("name", item.display_name.clone())],
                    )
                };
                self.log(message);
                self.spawn_content_scan();
            }
            Err(err) => {
                self.log(self.tr_repl(Text::MsgToggleContentFailed, &[("error", err.to_string())]));
            }
        }
    }

    pub(crate) fn delete_content(&mut self, key: &str) {
        let Some(item) = self
            .installed_content
            .iter()
            .find(|item| item.key() == key)
            .cloned()
        else {
            return;
        };
        let Some(instance) = self.selected_instance() else {
            return;
        };
        match fogueira_core::content::manage::delete_content(&self.paths, &instance, &item) {
            Ok(()) => {
                self.log(self.tr_repl(
                    Text::MsgContentDeleted,
                    &[("name", item.display_name.clone())],
                ));
                self.installed_content
                    .retain(|existing| existing.key() != key);
                self.content_updates.remove(key);
            }
            Err(err) => {
                self.log(self.tr_repl(Text::MsgDeleteContentFailed, &[("error", err.to_string())]));
            }
        }
    }

    /// Checa, em segundo plano, se cada item com proveniência está
    /// desatualizado. O resultado alimenta `content_updates`: o botão
    /// Atualizar só aparece para quem está no mapa (com versão nova).
    /// Roda ao montar/recarregar a lista (scan) — nunca na abertura da GUI
    /// a cada tick.
    pub(crate) fn spawn_content_update_check(&mut self) {
        self.content_update_rx = None;
        let Some(instance) = self.selected_instance() else {
            return;
        };
        let items: Vec<fogueira_core::content::scan::InstalledContent> =
            self.installed_content.clone();
        if !items.iter().any(|item| {
            item.entry
                .as_ref()
                .is_some_and(|entry| entry.source.is_some() && entry.project_id.is_some())
        }) {
            return;
        }
        let generation = self.next_gen();
        self.content_update_gen = generation;
        let paths = self.paths.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.content_update_rx = Some(rx);
        self.log(self.tr(Text::MsgCheckingUpdates));
        std::thread::spawn(move || {
            let mut updates = std::collections::HashMap::new();
            let http = default_client();
            let Ok(registry) = fogueira_core::drivers::DriverRegistry::load(&paths, http) else {
                let _ = tx.send((generation, updates));
                return;
            };
            let loader_name = if instance.loader.is_default() {
                None
            } else {
                Some(instance.loader.kind.clone())
            };
            for item in &items {
                let Some(entry) = &item.entry else { continue };
                let (Some(source_id), Some(project_id)) =
                    (entry.source.as_deref(), entry.project_id.as_deref())
                else {
                    continue;
                };
                let Some(driver) = registry.by_id(source_id) else {
                    continue;
                };
                let Ok(versions) = FogoSource::new(driver).versions(
                    project_id,
                    Some(&instance.game_version),
                    loader_name.as_deref(),
                ) else {
                    continue;
                };
                if let Some(candidate) = fogueira_core::sources::outdated_candidate(
                    entry.version_id.as_deref(),
                    &versions,
                ) {
                    updates.insert(item.key(), candidate.id.clone());
                }
            }
            let _ = tx.send((generation, updates));
        });
    }

    pub(crate) fn drain_content_update_check(&mut self) {
        let polled = match &self.content_update_rx {
            Some(rx) => poll(rx),
            None => return,
        };
        match polled {
            Poll::Pending => {}
            Poll::Dead => {
                self.content_update_rx = None;
            }
            Poll::Ready((generation, updates)) => {
                self.content_update_rx = None;
                if generation != self.content_update_gen {
                    return;
                }
                self.content_updates = updates;
            }
        }
    }

    pub(crate) fn spawn_content_update(&mut self, key: &str) {
        if self.content_rx.is_some() {
            let message = self.tr(Text::MsgDownloadInProgress);
            self.log(message);
            return;
        }
        let Some(item) = self
            .installed_content
            .iter()
            .find(|item| item.key() == key)
            .cloned()
        else {
            return;
        };
        let Some(entry) = item.entry.clone() else {
            let message = self.tr(Text::MsgNoProvenance);
            self.log(message);
            return;
        };
        let (Some(source_id), Some(project_id)) = (entry.source.clone(), entry.project_id.clone())
        else {
            let message = self.tr(Text::MsgProvenanceIncomplete);
            self.log(message);
            return;
        };
        let Some(instance) = self.selected_instance() else {
            let message = self.tr(Text::MsgSelectInstance);
            self.log(message);
            return;
        };
        let kind = item.kind;
        let paths = self.paths.clone();
        let texts = self.texts.clone();
        let generation = self.next_gen();
        self.content_gen = generation;
        let (tx, rx) = std::sync::mpsc::channel();
        self.content_rx = Some(rx);
        std::thread::spawn(move || {
            let progress = |message: String| {
                let _ = tx.send(ContentEvent::Progress(generation, message));
            };
            let fail = |message: String| {
                let _ = tx.send(ContentEvent::Done(generation, Err(message)));
            };
            let http = default_client();
            let registry = match fogueira_core::drivers::DriverRegistry::load(&paths, http.clone())
            {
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
            let Some(driver) = registry.by_id(&source_id) else {
                fail(tr_repl(
                    Text::MsgSourceMissing,
                    &texts,
                    &[("id", source_id.clone())],
                ));
                return;
            };
            let loader_name = if instance.loader.is_default() {
                None
            } else {
                Some(instance.loader.kind.as_str())
            };
            let versions = match FogoSource::new(driver).versions(
                &project_id,
                Some(&instance.game_version),
                loader_name,
            ) {
                Ok(versions) => versions,
                Err(err) => {
                    fail(tr_repl(
                        Text::MsgCheckUpdatesFailed,
                        &texts,
                        &[("error", err.to_string())],
                    ));
                    return;
                }
            };
            // Só atualiza se a mais nova (pela declaração da fonte) tiver
            // outro id: já-está-atualizado não vira download à toa.
            let Some(new_version) =
                fogueira_core::sources::outdated_candidate(entry.version_id.as_deref(), &versions)
                    .cloned()
            else {
                let _ = tx.send(ContentEvent::Done(
                    generation,
                    Ok(tr(Text::MsgAlreadyLatest, &texts).to_string()),
                ));
                return;
            };
            let Some(new_file) = new_version.primary_file().cloned() else {
                fail(tr(Text::MsgNewVersionNoFile, &texts).to_string());
                return;
            };
            let loader_driver = if instance.loader.is_default() {
                None
            } else {
                registry
                    .by_id(&instance.loader.kind)
                    .map(fogueira_core::loaders::FogoLoader::new)
            };
            let new_entry = fogueira_core::content::index::ContentEntry {
                source: Some(source_id.clone()),
                project_id: Some(project_id.clone()),
                version_id: Some(new_version.id.clone()),
                filename: new_file.filename.clone(),
                sha1: new_file.sha1.clone(),
                enabled: true,
                kind: kind.as_str().to_string(),
                name: entry.name.clone(),
            };
            if let Err(err) = fogueira_core::content::install_content_file(
                &paths,
                &instance,
                &http,
                loader_driver.as_ref(),
                kind,
                &new_file,
                Some(&new_entry),
                &progress,
            ) {
                fail(tr_repl(
                    Text::MsgInstallUpdateFailed,
                    &texts,
                    &[("error", err.to_string())],
                ));
                return;
            }
            if let Err(err) =
                fogueira_core::content::manage::delete_content(&paths, &instance, &item)
            {
                fail(tr_repl(
                    Text::MsgInstallUpdateFailed,
                    &texts,
                    &[("error", err.to_string())],
                ));
                return;
            }
            let _ = tx.send(ContentEvent::Done(
                generation,
                Ok(tr_repl(
                    Text::MsgContentUpdated,
                    &texts,
                    &[("filename", new_file.filename.clone())],
                )),
            ));
        });
    }
}
