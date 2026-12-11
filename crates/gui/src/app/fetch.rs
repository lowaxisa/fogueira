use super::{App, EXPLORE_PAGE_SIZE, Poll, poll};
use fogueira_core::http::default_client;
use fogueira_core::languages::Text;
use fogueira_core::sources::{ContentKind, FogoSource, ModSource, SearchQuery};

impl App {
    pub(crate) fn spawn_game_versions(&mut self) {
        if self.versions_loaded || self.versions_rx.is_some() {
            return;
        }
        self.log(self.tr(Text::MsgLoadingVersionsList));
        let generation = self.next_gen();
        self.versions_gen = generation;
        let paths = self.paths.clone();
        let texts = self.texts.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.versions_rx = Some(rx);
        std::thread::spawn(move || {
            let http = default_client();
            let result = (|| -> Result<(Vec<String>, Option<String>), String> {
                let registry = fogueira_core::drivers::DriverRegistry::load(&paths, http)
                    .map_err(|err| err.to_string())?;
                let driver = registry.first_with_capability("game").ok_or_else(|| {
                    fogueira_core::languages::tr(Text::MsgNoGameDriver, &texts).to_string()
                })?;
                let versions = fogueira_core::minecraft::FogoGame::new(driver)
                    .versions()
                    .map_err(|err| err.to_string())?;
                let latest_release = versions
                    .iter()
                    .find(|version| version.kind == "release")
                    .map(|version| version.id.clone());
                Ok((
                    versions.iter().map(|version| version.id.clone()).collect(),
                    latest_release,
                ))
            })();
            let _ = tx.send((generation, result));
        });
    }

    pub(crate) fn drain_versions(&mut self) {
        let polled = match &self.versions_rx {
            Some(rx) => poll(rx),
            None => return,
        };
        match polled {
            Poll::Pending => {}
            Poll::Dead => {
                self.versions_rx = None;
                let message = self.tr(Text::MsgJobLost);
                self.log(message);
            }
            Poll::Ready((generation, result)) => {
                self.versions_rx = None;
                if generation != self.versions_gen {
                    return;
                }
                match result {
                    Ok((ids, latest_release)) => {
                        self.available_versions = ids;
                        self.versions_loaded = true;
                        if self.new_version.trim().is_empty()
                            && let Some(latest) = latest_release
                        {
                            self.new_version = latest;
                        }
                        self.log(self.tr_repl(
                            Text::MsgVersionsLoaded,
                            &[("count", self.available_versions.len().to_string())],
                        ));
                    }
                    Err(err) => {
                        self.log(self.tr_repl(Text::MsgLoadVersionsFailed, &[("error", err)]));
                    }
                }
            }
        }
    }

    pub(crate) fn spawn_loader_versions(&mut self) {
        // Job anterior em voo pertence a outro kind/versão: descartar o
        // canal (resultado velho nunca chega) e disparar o novo.
        self.loader_versions_rx = None;
        let kind = self.loader_kind.clone();
        let game_version = if self.editing.is_some() {
            self.edit_version.clone()
        } else {
            self.new_version.clone()
        };
        self.loader_versions_loaded_key = format!("{kind}@{game_version}");
        let generation = self.next_gen();
        self.loader_versions_gen = generation;
        let paths = self.paths.clone();
        let texts = self.texts.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.loader_versions_rx = Some(rx);
        self.log(self.tr(Text::MsgLoadingLoaderVersions));
        std::thread::spawn(move || {
            let http = default_client();
            let result = (|| -> Result<Vec<String>, String> {
                let registry = fogueira_core::drivers::DriverRegistry::load(&paths, http)
                    .map_err(|err| err.to_string())?;
                let driver = registry
                    .by_id_and_capability(&kind, "loader")
                    .ok_or_else(|| {
                        fogueira_core::languages::tr_repl(
                            Text::MsgDriverNotFound,
                            &texts,
                            &[("id", kind.clone())],
                        )
                    })?;
                let versions = fogueira_core::loaders::FogoLoader::new(driver)
                    .versions(&game_version)
                    .map_err(|err| err.to_string())?;
                Ok(versions
                    .iter()
                    .map(|version| version.version_id.clone())
                    .collect())
            })();
            let _ = tx.send((generation, result));
        });
    }

    pub(crate) fn drain_loader_versions(&mut self) {
        let polled = match &self.loader_versions_rx {
            Some(rx) => poll(rx),
            None => return,
        };
        match polled {
            Poll::Pending => {}
            Poll::Dead => {
                self.loader_versions_rx = None;
                self.loader_versions_loaded_key.clear();
                let message = self.tr(Text::MsgJobLost);
                self.log(message);
            }
            Poll::Ready((generation, result)) => {
                self.loader_versions_rx = None;
                if generation != self.loader_versions_gen {
                    return;
                }
                match result {
                    Ok(ids) => {
                        self.available_loader_versions = ids;
                        self.log(self.tr_repl(
                            Text::MsgLoaderVersionsLoaded,
                            &[("count", self.available_loader_versions.len().to_string())],
                        ));
                    }
                    Err(err) => {
                        self.loader_versions_loaded_key.clear();
                        self.log(
                            self.tr_repl(Text::MsgLoadLoaderVersionsFailed, &[("error", err)]),
                        );
                    }
                }
            }
        }
    }

    pub(crate) fn spawn_search(&mut self) {
        // Busca nova substitui a anterior em voo (token invalida o velho).
        self.search_rx = None;
        let instance = self.selected_instance();
        let query = SearchQuery {
            text: self.explore_query.trim().to_string(),
            kind: ContentKind::from_name(&self.explore_kind).unwrap_or_default(),
            game_version: instance.as_ref().map(|item| item.game_version.clone()),
            loader: instance.as_ref().and_then(|item| {
                if item.loader.is_default() {
                    None
                } else {
                    Some(item.loader.kind.clone())
                }
            }),
            limit: EXPLORE_PAGE_SIZE as usize,
            offset: self.explore_offset as usize,
            ..Default::default()
        };
        let source_id = self.explore_source.clone();
        let generation = self.next_gen();
        self.search_gen = generation;
        let paths = self.paths.clone();
        let texts = self.texts.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.search_rx = Some(rx);
        self.log(self.tr_repl(Text::MsgSearching, &[("query", query.text.clone())]));
        std::thread::spawn(move || {
            let http = default_client();
            let result = (|| -> Result<fogueira_core::sources::SearchResults, String> {
                let registry = fogueira_core::drivers::DriverRegistry::load(&paths, http)
                    .map_err(|err| err.to_string())?;
                let driver = registry
                    .by_id_and_capability(&source_id, "source")
                    .ok_or_else(|| {
                        fogueira_core::languages::tr_repl(
                            Text::MsgSourceNotFound,
                            &texts,
                            &[("id", source_id.clone())],
                        )
                    })?;
                FogoSource::new(driver)
                    .search(&query)
                    .map_err(|err| err.to_string())
            })();
            let _ = tx.send((generation, result));
        });
    }

    pub(crate) fn drain_search(&mut self) {
        let polled = match &self.search_rx {
            Some(rx) => poll(rx),
            None => return,
        };
        match polled {
            Poll::Pending => {}
            Poll::Dead => {
                self.search_rx = None;
                let message = self.tr(Text::MsgJobLost);
                self.log(message);
            }
            Poll::Ready((generation, result)) => {
                self.search_rx = None;
                if generation != self.search_gen {
                    return;
                }
                match result {
                    Ok(results) => {
                        self.explore_results = results.hits;
                        self.explore_total = results.total;
                        self.explore_selected = None;
                        self.explore_versions.clear();
                        self.log(self.tr_repl(
                            Text::MsgSearchResults,
                            &[("count", self.explore_results.len().to_string())],
                        ));
                    }
                    Err(err) => {
                        self.log(self.tr_repl(Text::MsgSearchFailed, &[("error", err)]));
                    }
                }
            }
        }
    }

    pub(crate) fn spawn_project_versions(&mut self) {
        // Projeto novo substitui o job anterior (senão o resultado do
        // projeto antigo preencheria a lista do novo).
        self.project_versions_rx = None;
        let Some(project_id) = self.explore_selected.clone() else {
            return;
        };
        let instance = self.selected_instance();
        let game_version = instance.as_ref().map(|item| item.game_version.clone());
        let loader = instance.as_ref().and_then(|item| {
            if item.loader.is_default() {
                None
            } else {
                Some(item.loader.kind.clone())
            }
        });
        let source_id = self.explore_source.clone();
        let generation = self.next_gen();
        self.project_versions_gen = generation;
        let paths = self.paths.clone();
        let texts = self.texts.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.project_versions_rx = Some(rx);
        std::thread::spawn(move || {
            let http = default_client();
            let result = (|| -> Result<Vec<fogueira_core::sources::ProjectVersion>, String> {
                let registry = fogueira_core::drivers::DriverRegistry::load(&paths, http)
                    .map_err(|err| err.to_string())?;
                let driver = registry
                    .by_id_and_capability(&source_id, "source")
                    .ok_or_else(|| {
                        fogueira_core::languages::tr_repl(
                            Text::MsgSourceNotFound,
                            &texts,
                            &[("id", source_id.clone())],
                        )
                    })?;
                FogoSource::new(driver)
                    .versions(&project_id, game_version.as_deref(), loader.as_deref())
                    .map_err(|err| err.to_string())
            })();
            let _ = tx.send((generation, result));
        });
    }

    pub(crate) fn drain_project_versions(&mut self) {
        let polled = match &self.project_versions_rx {
            Some(rx) => poll(rx),
            None => return,
        };
        match polled {
            Poll::Pending => {}
            Poll::Dead => {
                self.project_versions_rx = None;
                let message = self.tr(Text::MsgJobLost);
                self.log(message);
            }
            Poll::Ready((generation, result)) => {
                self.project_versions_rx = None;
                if generation != self.project_versions_gen {
                    return;
                }
                match result {
                    Ok(versions) => {
                        self.explore_versions = versions;
                        self.log(self.tr_repl(
                            Text::MsgProjectVersionsLoaded,
                            &[("count", self.explore_versions.len().to_string())],
                        ));
                    }
                    Err(err) => {
                        self.log(self.tr_repl(Text::MsgLoadVersionsFailed, &[("error", err)]));
                    }
                }
            }
        }
    }
}
