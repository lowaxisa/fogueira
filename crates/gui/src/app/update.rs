use super::{App, Message, Page};
use fogueira_core::instance::{Instance, LoaderRef};
use fogueira_core::sources::ContentKind;
use iced::Task;

pub(crate) fn update(state: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::Navigate(page) => {
            state.page = page;
            state.version_picker_open = false;
            state.loader_picker_open = false;
            if page != Page::Instances {
                state.editing = None;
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
            state.log(state.tr_repl("msg.version_chosen", &[("id", id)]));
        }
        Message::OpenLoaderPicker => {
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
            state.log(state.tr_repl("msg.loader_chosen", &[("loader", picked)]));
        }
        Message::ExploreQueryChanged(value) => state.explore_query = value,
        Message::ExploreKindChanged(kind) => state.explore_kind = kind,
        Message::ExploreSourceChanged(source) => {
            state.explore_source = source.clone();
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
        Message::MemoryChanged(value) => state.settings.memory_max_mb = value as u32,
        Message::CreateUser => state.create_user(),
        Message::ActivateUser(id) => state.activate_user(id),
        Message::DeleteUser(id) => state.delete_user(id),
        Message::CreateInstance => {
            let Some(owner) = state.active_user else {
                let message = state.tr("msg.create_user_first");
                state.say(message);
                return Task::none();
            };
            let name = state.new_name.trim().to_string();
            let version = state.new_version.trim().to_string();
            if name.is_empty() || version.is_empty() {
                let message = state.tr("msg.instance_name_version_required");
                state.say(message);
            } else {
                let mut instance = Instance::new(name, version, owner);
                match LoaderRef::parse(&state.new_loader) {
                    Some(loader) => instance.loader = loader,
                    None => {
                        let message = state.tr_repl(
                            "msg.loader_invalid",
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
                        let message = state.tr("msg.instance_created");
                        state.say(message);
                    }
                    Err(err) => {
                        let message = state
                            .tr_repl("msg.create_instance_failed", &[("error", err.to_string())]);
                        state.say(message);
                    }
                }
            }
        }
        Message::SelectInstance(id) => {
            state.selected = state.instances.iter().position(|item| item.id == id);
            state.loaded_instance = None;
            state.sync_edit_fields();
        }
        Message::EditInstance(id) => {
            state.selected = state.instances.iter().position(|item| item.id == id);
            state.editing = Some(id);
            state.loaded_instance = None;
            state.sync_edit_fields();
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
                        let message = state.tr("msg.stopping_game");
                        state.say(message);
                    }
                    Err(err) => {
                        let message =
                            state.tr_repl("msg.stop_failed", &[("error", err.to_string())]);
                        state.say(message);
                    }
                }
            }
        }
        Message::SaveSettings => {
            let provider = state.java_provider.trim().to_string();
            state.settings.java_provider = if provider.is_empty() {
                None
            } else {
                Some(provider)
            };
            if !state.selected_language.trim().is_empty() {
                state.settings.language = state.selected_language.clone();
            }
            match state.settings.save(&state.paths) {
                Ok(()) => {
                    state.translations = fogueira_core::languages::load_language(
                        &state.paths,
                        &state.settings.language,
                    );
                    let message = state.tr("msg.settings_saved");
                    state.say(message);
                }
                Err(err) => {
                    let message = state.tr_repl("msg.save_failed", &[("error", err.to_string())]);
                    state.say(message);
                }
            }
        }
        Message::LanguageSelected(language) => {
            state.selected_language = language;
        }
        Message::ClearConsole => state.console.clear(),
        Message::OpenLogs => {
            let dir = fogueira_core::logging::current_path()
                .and_then(|path| path.parent().map(|parent| parent.to_path_buf()))
                .unwrap_or_else(|| state.paths.logs());
            let _ = std::process::Command::new("explorer").arg(&dir).spawn();
            state.log(state.tr_repl("msg.logs_folder", &[("path", dir.display().to_string())]));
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
