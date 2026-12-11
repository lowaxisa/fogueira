//! Scan do conteúdo instalado de uma instância (job em thread).
//! Extraído de `content_jobs.rs`: responsabilidade única — varredura.

use super::{App, Poll, poll};
use fogueira_core::http::default_client;
use fogueira_core::languages::{Text, tr};

impl App {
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
        let texts = self.texts.clone();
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
                            .by_id_and_capability(&instance.loader.kind, "loader")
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
                                return Err(tr(Text::CoreErrorNoLoaderDriver, &texts).to_string());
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
}
