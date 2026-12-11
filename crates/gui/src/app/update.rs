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
            // Confirmação pendente, subpágina de edição e UUID visível não
            // sobrevivem à troca de página.
            state.pending_delete = None;
            if page != Page::Account {
                state.editing_user = None;
                state.show_uuid = false;
            }
            // Sair do Explorar zera busca/paginação: voltar é página 1 limpa.
            if page != Page::Explore {
                state.reset_explore();
            }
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
            // A paginação volta para a primeira página.
            state.reset_explore();
        }
        Message::ExploreSourceChanged(source) => {
            state.explore_source = source.clone();
            state.reset_explore();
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
        Message::SearchClicked => {
            // Busca nova sempre começa na primeira página.
            state.explore_offset = 0;
            state.spawn_search();
        }
        Message::ExplorePagePrev => {
            if state.explore_offset >= super::EXPLORE_PAGE_SIZE {
                state.explore_offset -= super::EXPLORE_PAGE_SIZE;
                state.spawn_search();
            }
        }
        Message::ExplorePageNext => {
            if state.explore_offset + super::EXPLORE_PAGE_SIZE < state.explore_total {
                state.explore_offset += super::EXPLORE_PAGE_SIZE;
                state.spawn_search();
            }
        }
        Message::ProjectSelected(id) => {
            state.explore_selected = Some(id);
            state.explore_versions.clear();
            state.spawn_project_versions();
        }
        Message::InstallContentVersion(version_id) => state.spawn_content_install(&version_id),
        Message::RefreshContent => state.spawn_content_scan(),
        Message::ToggleContent(key) => state.toggle_content(&key),
        // Excluir pede confirmação antes de qualquer remoção.
        Message::DeleteContent(key) => {
            let label = state
                .installed_content
                .iter()
                .find(|item| item.key() == key)
                .map(|item| item.display_name.clone())
                .unwrap_or_else(|| key.clone());
            state.pending_delete = Some(super::PendingDelete::Content(key, label));
        }
        Message::UpdateContent(key) => state.spawn_content_update(&key),
        Message::EditNameChanged(value) => state.edit_name = value,
        Message::EditJavaMajorChanged(value) => state.edit_java_major = value,
        Message::EditJavaPathChanged(value) => state.edit_java_path = value,
        Message::EditJavaArgsChanged(value) => state.edit_java_args = value,
        Message::CreateUser => state.create_user(),
        Message::ActivateUser(id) => state.activate_user(id),
        Message::DeleteUser(id) => {
            let label = state
                .accounts
                .iter()
                .find(|account| account.id == id)
                .map(|account| account.username.clone())
                .unwrap_or_default();
            state.pending_delete = Some(super::PendingDelete::User(id, label));
        }
        Message::CreateInstance => {
            let Some(owner) = state.active_user.clone() else {
                let message = state.tr(Text::MsgCreateUserFirst);
                state.say(message);
                return Task::none();
            };
            let name = state.new_name.trim().to_string();
            let version = state.new_version.trim().to_string();
            if name.is_empty() || version.is_empty() {
                let message = state.tr(Text::MsgInstanceNameVersionRequired);
                state.say(message);
            } else if state
                .instances
                .iter()
                .any(|item| item.folder_name() == Instance::folder_slug(&name))
            {
                let message = state.tr(Text::MsgInstanceNameTaken);
                state.say(message);
                return Task::none();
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
                            .position(|item| item.folder_name() == instance.folder_name());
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
        Message::SelectInstance(folder) => {
            state.selected = state
                .instances
                .iter()
                .position(|item| item.folder_name() == folder);
            state.loaded_instance = None;
            state.sync_edit_fields();
            // Versões do Explorar foram filtradas para a instância anterior
            // e o conteúdo listado é o dela: nada disso vale para a nova.
            state.reset_explore();
            state.installed_content.clear();
            state.content_updates.clear();
            state.content_update_rx = None;
        }
        Message::EditInstance(folder) => {
            state.selected = state
                .instances
                .iter()
                .position(|item| item.folder_name() == folder);
            state.editing = Some(folder);
            state.loaded_instance = None;
            state.sync_edit_fields();
            state.reset_explore();
            state.installed_content.clear();
            state.content_updates.clear();
            state.content_update_rx = None;
        }
        Message::CloseEditor => state.editing = None,
        Message::SaveInstanceConfig => state.save_instance_config(),
        Message::DeleteInstance(folder) => {
            let label = state
                .instances
                .iter()
                .find(|instance| instance.folder_name() == folder)
                .map(|instance| instance.name.clone())
                .unwrap_or_default();
            state.pending_delete = Some(super::PendingDelete::Instance(folder, label));
        }
        Message::ConfirmDelete => match state.pending_delete.take() {
            Some(super::PendingDelete::User(id, _)) => state.delete_user(id),
            Some(super::PendingDelete::Instance(folder, _)) => state.delete_instance(&folder),
            Some(super::PendingDelete::Content(key, _)) => state.delete_content(&key),
            None => {}
        },
        Message::CancelDelete => state.pending_delete = None,
        Message::ToggleShowUuid => state.show_uuid = !state.show_uuid,
        Message::OpenUserEditor(id) => {
            state.editing_user = Some(id);
            state.show_uuid = false;
            state.custom_uuid.clear();
        }
        Message::CloseUserEditor => {
            state.editing_user = None;
            state.show_uuid = false;
        }
        Message::RegenerateUuidV3(id) => {
            state.regenerate_uuid(id, fogueira_core::accounts::PlayerUuidKind::V3)
        }
        Message::RegenerateUuidV4(id) => {
            state.regenerate_uuid(id, fogueira_core::accounts::PlayerUuidKind::V4)
        }
        Message::CustomUuidChanged(value) => state.custom_uuid = value,
        Message::SetCustomUuid => state.set_custom_uuid(),
        Message::Play => state.play_selected(),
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
            } else if state.install_rx.is_some() {
                // Instalação em andamento: descartar o canal impede o
                // lançamento no Done; a thread termina sozinha.
                state.install_rx = None;
                let message = state.tr(Text::MsgStoppingGame);
                state.log(message.clone());
                state.say(message);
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
            state.settings.java_provider = new_provider;
            match state
                .settings
                .save_for(&state.paths, state.active_user.as_deref())
            {
                Ok(()) => {
                    let message = state.tr(Text::MsgSettingsSaved);
                    state.say(message);
                }
                Err(err) => {
                    // Reverte o estado em memória: arquivo não foi gravado.
                    state.settings.java_provider = old_provider;
                    let message = state.tr_repl(Text::MsgSaveFailed, &[("error", err.to_string())]);
                    state.say(message);
                }
            }
        }
        Message::OpenLanguagePicker => {
            // Redescobre do disco: JSON novo/editado em languages/
            // aparece sem reiniciar o exe.
            state.languages = fogueira_core::languages::available_languages(&state.paths);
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
            match state
                .settings
                .save_for(&state.paths, state.active_user.as_deref())
            {
                Ok(()) => {
                    state.language = language.clone();
                    state.texts = fogueira_core::languages::dictionary(&state.paths, &language);
                    state.language_picker_open = false;
                }
                Err(err) => {
                    state.settings.language = old_language_id;
                    let message = state.tr_repl(Text::MsgSaveFailed, &[("error", err.to_string())]);
                    state.say(message);
                }
            }
        }
        Message::ForceRecreateDrivers => {
            // Sobrescreve só os drivers padrão shipped em drivers/;
            // extras do usuário ficam intactos.
            match fogueira_core::drivers::force_default_drivers(&state.paths) {
                Ok(count) => {
                    // Arquivos padrão foram reescritos no disco:
                    // invalida o snapshot antes do refresh para ele
                    // recarregar do disco (único ponto de frescor).
                    state.drivers = None;
                    state.refresh_driver_infos();
                    let message =
                        state.tr_repl(Text::MsgDriversRecreated, &[("count", count.to_string())]);
                    state.say(message);
                }
                Err(err) => {
                    let message = state.tr_repl(
                        Text::MsgRecreateDriversFailed,
                        &[("error", err.to_string())],
                    );
                    state.say(message);
                }
            }
        }
        Message::ForceRecreateLanguages => {
            // Sobrescreve só os JSONs padrão shipped em languages/;
            // idiomas extras do usuário ficam intactos. Depois recarrega
            // o dicionário do idioma ativo para valer na hora.
            match fogueira_core::languages::force_default_languages(&state.paths) {
                Ok(count) => {
                    state.languages = fogueira_core::languages::available_languages(&state.paths);
                    let current_id = state.language.id().to_string();
                    state.language =
                        fogueira_core::languages::resolve_language(&state.languages, &current_id);
                    state.texts =
                        fogueira_core::languages::dictionary(&state.paths, &state.language);
                    let message =
                        state.tr_repl(Text::MsgLanguagesRecreated, &[("count", count.to_string())]);
                    state.say(message);
                }
                Err(err) => {
                    let message = state.tr_repl(
                        Text::MsgRecreateLanguagesFailed,
                        &[("error", err.to_string())],
                    );
                    state.say(message);
                }
            }
        }
        Message::ClearConsole => state.console.clear(),
        Message::AboutScrolled(offset_y) => {
            state.about_offset_y = offset_y.max(0.0);
        }
        Message::OpenLogs => {
            let dir = fogueira_core::logging::current_path()
                .and_then(|path| path.parent().map(|parent| parent.to_path_buf()))
                .unwrap_or_else(|| state.paths.logs());
            let opener = if cfg!(windows) {
                "explorer"
            } else if cfg!(target_os = "macos") {
                "open"
            } else {
                "xdg-open"
            };
            let _ = std::process::Command::new(opener).arg(&dir).spawn();
            state.log(state.tr_repl(Text::MsgLogsFolder, &[("path", dir.display().to_string())]));
        }
        Message::Tick => {
            // Rotinas periódicas vencidas (`routine(ctx)` a cada
            // `interval_ms` do meta); erro é logado no núcleo.
            if let Some(drivers) = &state.drivers {
                drivers.run_due_routines();
            }
            state.pump_console();
            state.drain_install();
            state.drain_versions();
            state.drain_loader_versions();
            state.drain_search();
            state.drain_project_versions();
            state.drain_content();
            state.drain_content_scan();
            state.drain_content_update_check();
            fogueira_core::logging::flush();
        }
        Message::WindowMinimize => {
            return iced::window::latest().then(|id| match id {
                Some(id) => iced::window::minimize(id, true),
                None => Task::none(),
            });
        }
        Message::WindowToggleMaximize => {
            state.window_maximized = !state.window_maximized;
            return iced::window::latest().then(|id| match id {
                Some(id) => iced::window::toggle_maximize(id),
                None => Task::none(),
            });
        }
        Message::WindowToggleFullscreen => {
            state.window_fullscreen = !state.window_fullscreen;
            let mode = if state.window_fullscreen {
                iced::window::Mode::Fullscreen
            } else {
                iced::window::Mode::Windowed
            };
            return iced::window::latest().then(move |id| match id {
                Some(id) => iced::window::set_mode(id, mode),
                None => Task::none(),
            });
        }
        Message::WindowDragStart => {
            return iced::window::latest().then(|id| match id {
                Some(id) => iced::window::drag(id),
                None => Task::none(),
            });
        }
        Message::Quit => {
            // Sem órfão: derruba o jogo rodando antes de sair.
            if let Some(handle) = &mut state.handle {
                let _ = handle.kill();
            }
            fogueira_core::logging::flush();
            return iced::exit();
        }
    }
    Task::none()
}
