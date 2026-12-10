use super::{App, Message, Page};
use fogueira_core::instance::{Instance, LoaderRef};
use fogueira_core::languages::Text;
use fogueira_core::sources::ContentKind;
use iced::Task;

pub(crate) fn update(state: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::Navigate(page) => {
            state.page = page;
            state.version_picker_open = false;
            state.loader_picker_open = false;
            state.language_picker_open = false;
            if page != Page::Instances {
                state.editing = None;
            }
            if page == Page::Explore {
                state.refresh_driver_infos();
            }
            if page == Page::Content {
                state.spawn_content_scan();
            }
        }
        Message::PlayerNameChanged(value) => state.player_name = value,
        Message::ProviderChanged(value) => state.java_provider = value,
        Message::InstanceNameChanged(value) => state.new_name = value,
        Message::OpenVersionPicker => {
            state.spawn_game_versions();
            state.version_search.clear();
            state.version_picker_open = true;
        }
        Message::CloseVersionPicker => state.version_picker_open = false,
        Message::VersionSearchChanged(value) => state.version_search = value,
        Message::PickVersion(id) => {
            if state.editing.is_some() {
                state.edit_version = id.clone();
            } else {
                state.new_version = id.clone();
            }
            state.version_picker_open = false;
            state.log(state.tr_repl(Text::MsgVersionChosen, &[("id", id)]));
        }
        Message::OpenLoaderPicker => {
            state.refresh_driver_infos();
            let current = if state.editing.is_some() {
                state.edit_loader.clone()
            } else {
                state.new_loader.clone()
            };
            let prefix = current
                .split(':')
                .next()
                .unwrap_or("")
                .trim()
                .to_lowercase();
            let is_loader_driver = state.driver_infos.iter().any(|info| {
                info.id == prefix && info.capabilities.iter().any(|cap| cap == "loader")
            });
            if is_loader_driver {
                state.loader_kind = prefix;
            }
            if state.loader_versions_loaded_key
                != format!(
                    "{}@{}",
                    state.loader_kind,
                    if state.editing.is_some() {
                        state.edit_version.clone()
                    } else {
                        state.new_version.clone()
                    }
                )
            {
                state.available_loader_versions.clear();
            }
            state.spawn_loader_versions();
            state.loader_search.clear();
            state.loader_picker_open = true;
        }
        Message::CloseLoaderPicker => state.loader_picker_open = false,
        Message::LoaderSearchChanged(value) => state.loader_search = value,
        Message::LoaderKindSelected(kind) => {
            state.loader_kind = kind;
            state.loader_versions_loaded_key.clear();
            state.available_loader_versions.clear();
            state.spawn_loader_versions();
        }
        Message::PickLoaderVersion(id) => {
            let picked = format!("{}:{id}", state.loader_kind);
            if state.editing.is_some() {
                state.edit_loader = picked.clone();
            } else {
                state.new_loader = picked.clone();
            }
            state.loader_picker_open = false;
            state.log(state.tr_repl(Text::MsgLoaderChosen, &[("loader", picked)]));
        }
        Message::ExploreQueryChanged(value) => state.explore_query = value,
        Message::ExploreKindChanged(kind) => {
            state.explore_kind = kind;
            // Resultado/versões eram da combinação anterior: limpar para
            // não instalar (com proveniência errada) a partir deles.
            state.explore_results.clear();
            state.explore_selected = None;
            state.explore_versions.clear();
            state.project_versions_rx = None;
        }
        Message::ExploreSourceChanged(source) => {
            state.explore_source = source.clone();
            state.explore_results.clear();
            state.explore_selected = None;
            state.explore_versions.clear();
            state.project_versions_rx = None;
            // Se o tipo atual não é suportado pela nova fonte, usa o primeiro dela.
            let kinds: Vec<String> = state
                .driver_infos
                .iter()
                .find(|info| info.id == source)
                .map(|info| {
                    info.kinds
                        .iter()
                        .filter(|kind| ContentKind::from_name(kind).is_some())
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            if !kinds.is_empty() && !kinds.contains(&state.explore_kind) {
                state.explore_kind = kinds[0].clone();
            }
        }
        Message::SearchClicked => state.spawn_search(),
        Message::ProjectSelected(id) => {
            state.explore_selected = Some(id);
            state.explore_versions.clear();
            state.spawn_project_versions();
        }
        Message::InstallContentVersion(version_id) => state.spawn_content_install(&version_id),
        Message::RefreshContent => state.spawn_content_scan(),
        Message::ToggleContent(key) => state.toggle_content(&key),
        Message::DeleteContent(key) => state.delete_content(&key),
        Message::UpdateContent(key) => state.spawn_content_update(&key),
        Message::EditNameChanged(value) => state.edit_name = value,
        Message::EditMemoryChanged(value) => state.edit_memory = value,
        Message::EditJavaMajorChanged(value) => state.edit_java_major = value,
        Message::EditJavaPathChanged(value) => state.edit_java_path = value,
        Message::MemoryChanged(value) => state.memory_draft_mb = value as u32,
        Message::CreateUser => state.create_user(),
        Message::ActivateUser(id) => state.activate_user(id),
        Message::DeleteUser(id) => state.delete_user(id),
        Message::CreateInstance => {
            let Some(owner) = state.active_user else {
                let message = state.tr(Text::MsgCreateUserFirst);
                state.say(message);
                return Task::none();
            };
            let name = state.new_name.trim().to_string();
            let version = state.new_version.trim().to_string();
            if name.is_empty() || version.is_empty() {
                let message = state.tr(Text::MsgInstanceNameVersionRequired);
                state.say(message);
            } else {
                let mut instance = Instance::new(name, version, owner);
                match LoaderRef::parse(&state.new_loader) {
                    Some(loader) => instance.loader = loader,
                    None => {
                        let message = state.tr_repl(
                            Text::MsgLoaderInvalid,
                            &[("loader", state.new_loader.clone())],
                        );
                        state.say(message);
                        return Task::none();
                    }
                }
                match instance.save(&state.paths) {
                    Ok(()) => {
                        state.reload_instances();
                        state.selected = state
                            .instances
                            .iter()
                            .position(|item| item.id == instance.id);
                        state.loaded_instance = None;
                        state.sync_edit_fields();
                        let message = state.tr(Text::MsgInstanceCreated);
                        state.say(message);
                    }
                    Err(err) => {
                        let message = state
                            .tr_repl(Text::MsgCreateInstanceFailed, &[("error", err.to_string())]);
                        state.say(message);
                    }
                }
            }
        }
        Message::SelectInstance(id) => {
            state.selected = state.instances.iter().position(|item| item.id == id);
            state.loaded_instance = None;
            state.sync_edit_fields();
            // Versões do Explorar foram filtradas para a instância anterior
            // e o conteúdo listado é o dela: nada disso vale para a nova.
            state.explore_selected = None;
            state.explore_versions.clear();
            state.project_versions_rx = None;
            state.installed_content.clear();
        }
        Message::EditInstance(id) => {
            state.selected = state.instances.iter().position(|item| item.id == id);
            state.editing = Some(id);
            state.loaded_instance = None;
            state.sync_edit_fields();
            state.explore_selected = None;
            state.explore_versions.clear();
            state.project_versions_rx = None;
            state.installed_content.clear();
        }
        Message::CloseEditor => state.editing = None,
        Message::SaveInstanceConfig => state.save_instance_config(),
        Message::DeleteInstance(id) => state.delete_instance(id),
        Message::Play => state.play_selected(false),
        Message::PlaySafe => state.play_selected(true),
        Message::Stop => {
            if let Some(handle) = &mut state.handle {
                match handle.kill() {
                    Ok(()) => {
                        let message = state.tr(Text::MsgStoppingGame);
                        state.say(message);
                    }
                    Err(err) => {
                        let message =
                            state.tr_repl(Text::MsgStopFailed, &[("error", err.to_string())]);
                        state.say(message);
                    }
                }
            }
        }
        Message::SaveSettings => {
            let provider = state.java_provider.trim().to_string();
            let new_provider = if provider.is_empty() {
                None
            } else {
                Some(provider)
            };
            let old_provider = state.settings.java_provider.clone();
            let old_memory = state.settings.memory_max_mb;
            state.settings.java_provider = new_provider;
            state.settings.memory_max_mb = state.memory_draft_mb;
            match state.settings.save(&state.paths) {
                Ok(()) => {
                    let message = state.tr(Text::MsgSettingsSaved);
                    state.say(message);
                }
                Err(err) => {
                    // Reverte o estado em memória: arquivo não foi gravado.
                    state.settings.java_provider = old_provider;
                    state.settings.memory_max_mb = old_memory;
                    let message = state.tr_repl(Text::MsgSaveFailed, &[("error", err.to_string())]);
                    state.say(message);
                }
            }
        }
        Message::OpenLanguagePicker => {
            state.language_search.clear();
            state.language_picker_open = true;
        }
        Message::CloseLanguagePicker => state.language_picker_open = false,
        Message::LanguageSearchChanged(value) => state.language_search = value,
        Message::PickLanguage(language) => {
            // Aplicação imediata: persiste o id e troca o idioma na hora.
            // Se o save falhar, reverte o id em memória (texts já é o antigo).
            let old_language_id = state.settings.language.clone();
            state.settings.language = language.id().to_string();
            match state.settings.save(&state.paths) {
                Ok(()) => {
                    state.language = language;
                    state.texts = fogueira_core::languages::dictionary(&state.paths, language);
                    state.language_picker_open = false;
                }
                Err(err) => {
                    state.settings.language = old_language_id;
                    let message = state.tr_repl(Text::MsgSaveFailed, &[("error", err.to_string())]);
                    state.say(message);
                }
            }
        }
        Message::ClearConsole => state.console.clear(),
        Message::OpenLogs => {
            let dir = fogueira_core::logging::current_path()
                .and_then(|path| path.parent().map(|parent| parent.to_path_buf()))
                .unwrap_or_else(|| state.paths.logs());
            let _ = std::process::Command::new("explorer").arg(&dir).spawn();
            state.log(state.tr_repl(Text::MsgLogsFolder, &[("path", dir.display().to_string())]));
        }
        Message::Tick => {
            state.pump_console();
            state.drain_install();
            state.drain_versions();
            state.drain_loader_versions();
            state.drain_search();
            state.drain_project_versions();
            state.drain_content();
            state.drain_content_scan();
        }
        Message::Quit => return iced::exit(),
    }
    Task::none()
}
