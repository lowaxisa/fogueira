use std::path::PathBuf;
use std::time::Duration;

use iced::widget::{
    Space, button, column, container, horizontal_rule, image, row, text, vertical_rule,
};
use iced::{Element, Length, Subscription, Task};
use uuid::Uuid;

use fogueira_core::accounts::{Account, AccountStore};
use fogueira_core::http::default_client;
use fogueira_core::instance::Instance;
use fogueira_core::minecraft::launch::{LaunchHandle, default_java};
use fogueira_core::minecraft::{
    build_launch, ensure_natives_installed, ensure_version_installed, spawn,
};
use fogueira_core::paths::Paths;
use fogueira_core::settings::Settings;

use crate::fire_icon;

fn load_instances(paths: &Paths, owner: Uuid) -> Vec<Instance> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(paths.user_instances(owner)) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Ok(id) = Uuid::parse_str(&name)
                && let Ok(instance) = Instance::load(paths, owner, id)
            {
                out.push(instance);
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    Home,
    Instances,
    Account,
    Settings,
    Console,
}

impl Page {
    fn label(self) -> &'static str {
        match self {
            Page::Home => "Início",
            Page::Instances => "Instâncias",
            Page::Account => "Conta",
            Page::Settings => "Configurações",
            Page::Console => "Console",
        }
    }

    const ALL: [Page; 5] = [
        Page::Home,
        Page::Instances,
        Page::Account,
        Page::Settings,
        Page::Console,
    ];
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Navigate(Page),
    PlayerNameChanged(String),
    ProviderChanged(String),
    InstanceNameChanged(String),
    OpenVersionPicker,
    CloseVersionPicker,
    VersionSearchChanged(String),
    PickVersion(String),
    EditNameChanged(String),
    EditMemoryChanged(String),
    EditJavaMajorChanged(String),
    EditJavaPathChanged(String),
    MemoryChanged(f32),
    CreateUser,
    ActivateUser(Uuid),
    DeleteUser(Uuid),
    CreateInstance,
    SelectInstance(Uuid),
    SaveInstanceConfig,
    DeleteInstance(Uuid),
    EditInstance(Uuid),
    CloseEditor,
    Play,
    Stop,
    SaveSettings,
    ClearConsole,
    OpenLogs,
    Tick,
    Quit,
}

pub(crate) enum InstallEvent {
    Progress(String),
    Done(Result<fogueira_core::minecraft::LaunchSpec, String>),
}

pub(crate) struct App {
    pub(crate) paths: Paths,
    pub(crate) settings: Settings,
    pub(crate) status: String,
    pub(crate) page: Page,
    pub(crate) accounts: Vec<Account>,
    pub(crate) active_user: Option<Uuid>,
    pub(crate) player_name: String,
    pub(crate) java_provider: String,
    pub(crate) new_name: String,
    pub(crate) new_version: String,
    pub(crate) version_picker_open: bool,
    pub(crate) version_search: String,
    pub(crate) available_versions: Vec<String>,
    pub(crate) versions_loaded: bool,
    pub(crate) instances: Vec<Instance>,
    pub(crate) selected: Option<usize>,
    pub(crate) loaded_instance: Option<Uuid>,
    pub(crate) edit_name: String,
    pub(crate) edit_version: String,
    pub(crate) editing: Option<Uuid>,
    pub(crate) edit_memory: String,
    pub(crate) edit_java_major: String,
    pub(crate) edit_java_path: String,
    pub(crate) console: Vec<String>,
    pub(crate) handle: Option<LaunchHandle>,
    pub(crate) install_rx: Option<std::sync::mpsc::Receiver<InstallEvent>>,
    pub(crate) versions_rx: Option<std::sync::mpsc::Receiver<Result<Vec<String>, String>>>,
    pub(crate) logo: image::Handle,
}

impl Default for App {
    fn default() -> Self {
        let paths = Paths::resolve().unwrap_or_else(|_| Paths::with_root("."));
        let _ = fogueira_core::logging::init(&paths);
        let settings = Settings::load(&paths).unwrap_or_default();
        let store = AccountStore::load(&paths).unwrap_or_default();
        let active_user = store.active;
        let instances = match active_user {
            Some(owner) => load_instances(&paths, owner),
            None => Vec::new(),
        };
        let selected = if instances.is_empty() { None } else { Some(0) };
        let java_provider = settings.java_provider.clone().unwrap_or_default();
        let (pixels, size) = fire_icon(64);
        let mut app = Self {
            paths,
            settings,
            status: "Pronto.".to_string(),
            page: Page::Home,
            accounts: store.accounts,
            active_user,
            player_name: "Player".to_string(),
            java_provider,
            new_name: "Vanilla".to_string(),
            new_version: "26.4".to_string(),
            version_picker_open: false,
            version_search: String::new(),
            available_versions: Vec::new(),
            versions_loaded: false,
            instances,
            selected,
            loaded_instance: None,
            edit_name: String::new(),
            edit_version: String::new(),
            editing: None,
            edit_memory: String::new(),
            edit_java_major: String::new(),
            edit_java_path: String::new(),
            console: Vec::new(),
            handle: None,
            install_rx: None,
            versions_rx: None,
            logo: image::Handle::from_rgba(size, size, pixels),
        };
        app.sync_edit_fields();
        app.log("Fogueira iniciando.");
        app.log(format!("Raiz de dados: {}", app.paths.root().display()));
        match &app.active_account() {
            Some(account) => app.log(format!(
                "Usuário ativo: {} ({})",
                account.username,
                account.uuid()
            )),
            None => app.log("Nenhum usuário ativo."),
        }
        app.log(format!("Instâncias carregadas: {}", app.instances.len()));
        app
    }
}

impl App {
    fn log(&mut self, line: impl Into<String>) {
        let line = line.into();
        if line.starts_with("ERRO") {
            fogueira_core::logging::error(line.clone());
        } else {
            fogueira_core::logging::info(line.clone());
        }
        self.console.push(line);
        if self.console.len() > 500 {
            let excess = self.console.len() - 500;
            self.console.drain(..excess);
        }
    }

    pub(crate) fn active_account(&self) -> Option<Account> {
        let id = self.active_user?;
        self.accounts
            .iter()
            .find(|account| account.id == id)
            .cloned()
    }

    fn refresh_accounts(&mut self) {
        let store = AccountStore::load(&self.paths).unwrap_or_default();
        self.accounts = store.accounts;
        self.active_user = store.active;
        self.reload_instances();
    }

    fn reload_instances(&mut self) {
        self.instances = match self.active_user {
            Some(owner) => load_instances(&self.paths, owner),
            None => Vec::new(),
        };
        self.selected = if self.instances.is_empty() {
            None
        } else {
            Some(0)
        };
        self.loaded_instance = None;
        self.sync_edit_fields();
    }

    fn activate_user(&mut self, id: Uuid) {
        let mut store = AccountStore::load(&self.paths).unwrap_or_default();
        store.active = Some(id);
        match store.save(&self.paths) {
            Ok(()) => {
                self.refresh_accounts();
                self.status = "Usuário ativo alterado.".to_string();
                self.log("Usuário ativo alterado.");
            }
            Err(err) => {
                self.status = format!("Falha ao salvar: {err}");
                self.log(format!("Falha ao salvar: {err}"));
            }
        }
    }

    fn delete_user(&mut self, id: Uuid) {
        let name = self
            .accounts
            .iter()
            .find(|account| account.id == id)
            .map(|account| account.username.clone())
            .unwrap_or_default();
        let mut store = AccountStore::load(&self.paths).unwrap_or_default();
        store.remove(id);
        if let Err(err) = store.save(&self.paths) {
            self.status = format!("Falha ao excluir usuário: {err}");
            self.log(format!("Falha ao excluir usuário: {err}"));
            return;
        }
        let dir = self.paths.user_dir(id);
        if dir.exists() {
            let _ = std::fs::remove_dir_all(&dir);
        }
        self.refresh_accounts();
        self.status = format!("Usuário '{name}' excluído (instâncias removidas).");
        self.log(format!("Usuário '{name}' excluído."));
    }

    fn create_user(&mut self) {
        let name = self.player_name.trim();
        let name = if name.is_empty() { "Player" } else { name };
        let account = match Account::offline(name) {
            Ok(account) => account,
            Err(err) => {
                self.status = format!("Usuário inválido: {err}");
                self.log(format!("Usuário inválido: {err}"));
                return;
            }
        };
        let mut store = AccountStore::load(&self.paths).unwrap_or_default();
        if store
            .accounts
            .iter()
            .any(|existing| existing.username.eq_ignore_ascii_case(&account.username))
        {
            self.status = format!("Já existe um usuário chamado '{name}'.");
            self.log(self.status.clone());
            return;
        }
        let username = account.username.clone();
        store.accounts.push(account.clone());
        store.active = Some(account.id);
        match store.save(&self.paths) {
            Ok(()) => {
                self.refresh_accounts();
                self.status = format!("Usuário ativo: {username}");
                self.log(format!("Usuário criado e ativado: {username}"));
            }
            Err(err) => {
                self.status = format!("Falha ao salvar usuário: {err}");
                self.log(format!("Falha ao salvar usuário: {err}"));
            }
        }
    }

    fn ensure_account(&mut self) -> Option<Account> {
        if let Some(account) = self.active_account() {
            return Some(account);
        }
        self.create_user();
        self.active_account()
    }

    fn selected_instance(&self) -> Option<Instance> {
        self.selected
            .and_then(|index| self.instances.get(index))
            .cloned()
    }

    fn sync_edit_fields(&mut self) {
        let selected_id = self
            .selected
            .and_then(|index| self.instances.get(index))
            .map(|instance| instance.id);
        if selected_id == self.loaded_instance {
            return;
        }
        self.loaded_instance = selected_id;
        match self
            .instances
            .iter()
            .find(|instance| Some(instance.id) == selected_id)
        {
            Some(instance) => {
                self.edit_name = instance.name.clone();
                self.edit_version = instance.game_version.clone();
                self.edit_memory = instance
                    .memory_max_mb
                    .map(|value| value.to_string())
                    .unwrap_or_default();
                self.edit_java_major = instance
                    .java_major_override
                    .map(|value| value.to_string())
                    .unwrap_or_default();
                self.edit_java_path = instance.java_path.clone().unwrap_or_default();
            }
            None => {
                self.edit_name.clear();
                self.edit_version.clear();
                self.edit_memory.clear();
                self.edit_java_major.clear();
                self.edit_java_path.clear();
            }
        }
    }

    fn save_instance_config(&mut self) {
        fn parse_opt(text: &str) -> std::result::Result<Option<u32>, String> {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                trimmed
                    .parse::<u32>()
                    .map(Some)
                    .map_err(|_| format!("número inválido: '{trimmed}'"))
            }
        }
        let edit_name = self.edit_name.trim().to_string();
        let edit_version = self.edit_version.trim().to_string();
        if edit_name.is_empty() || edit_version.is_empty() {
            self.status = "Nome e versão da instância são obrigatórios.".to_string();
            self.log(self.status.clone());
            return;
        }
        let memory = match parse_opt(&self.edit_memory) {
            Ok(value) => value,
            Err(err) => {
                self.status = err.clone();
                self.log(err);
                return;
            }
        };
        let java_major = match parse_opt(&self.edit_java_major) {
            Ok(value) => value,
            Err(err) => {
                self.status = err.clone();
                self.log(err);
                return;
            }
        };
        let Some(instance) = self
            .selected
            .and_then(|index| self.instances.get_mut(index))
        else {
            self.status = "Selecione uma instância.".to_string();
            self.log(self.status.clone());
            return;
        };
        instance.name = edit_name;
        instance.game_version = edit_version;
        instance.memory_max_mb = memory;
        instance.java_major_override = java_major;
        let java_path = self.edit_java_path.trim().to_string();
        instance.java_path = if java_path.is_empty() {
            None
        } else {
            Some(java_path)
        };
        let saved_id = instance.id;
        match instance.save(&self.paths) {
            Ok(()) => {
                self.status = "Configurações da instância salvas.".to_string();
                self.log(self.status.clone());
                self.reload_instances();
                self.selected = self.instances.iter().position(|item| item.id == saved_id);
                self.loaded_instance = None;
                self.sync_edit_fields();
            }
            Err(err) => {
                self.status = format!("Falha ao salvar: {err}");
                self.log(format!("Falha ao salvar: {err}"));
            }
        }
    }

    fn delete_instance(&mut self, id: Uuid) {
        let Some(instance) = self.instances.iter().find(|item| item.id == id).cloned() else {
            self.status = "Instância não encontrada.".to_string();
            self.log(self.status.clone());
            return;
        };
        if self.handle.is_some() {
            if let Some(handle) = &mut self.handle {
                let _ = handle.kill();
            }
            self.handle = None;
        }
        let dir = instance.dir(&self.paths);
        match std::fs::remove_dir_all(&dir) {
            Ok(()) => {
                if self.editing == Some(id) {
                    self.editing = None;
                }
                self.status = format!("Instância '{}' excluída.", instance.name);
                self.log(self.status.clone());
                self.reload_instances();
            }
            Err(err) => {
                self.status = format!("Falha ao excluir instância: {err}");
                self.log(format!("Falha ao excluir instância: {err}"));
            }
        }
    }

    fn play_selected(&mut self) {
        if self.handle.is_some() {
            self.status = "Um jogo já está rodando.".to_string();
            self.log(self.status.clone());
            return;
        }
        if self.install_rx.is_some() {
            self.status = "Instalação em andamento…".to_string();
            self.log(self.status.clone());
            return;
        }
        let Some(instance) = self.selected_instance() else {
            self.status = "Selecione uma instância.".to_string();
            self.log(self.status.clone());
            return;
        };
        let Some(account) = self.ensure_account() else {
            self.status = "Sem usuário para jogar.".to_string();
            self.log(self.status.clone());
            return;
        };
        let paths = self.paths.clone();
        let java_override = self.settings.java_override.clone();
        let java_provider = self.settings.java_provider.clone();
        let global_memory = self.settings.memory_max_mb;
        let (tx, rx) = std::sync::mpsc::channel();
        self.install_rx = Some(rx);
        self.status = format!("Instalando Minecraft {}…", instance.game_version);
        std::thread::spawn(move || {
            let progress = |message: String| {
                let _ = tx.send(InstallEvent::Progress(message));
            };
            let fail = |message: String| {
                let _ = tx.send(InstallEvent::Done(Err(message)));
            };
            let http = default_client();
            progress(format!("Instalando Minecraft {}…", instance.game_version));
            let installed = match ensure_version_installed(
                &paths,
                &instance,
                &http,
                &instance.game_version,
                &progress,
            ) {
                Ok(installed) => installed,
                Err(err) => {
                    fail(format!("ERRO ao instalar: {err}"));
                    return;
                }
            };
            progress("Versão instalada.".to_string());
            if let Err(err) =
                ensure_natives_installed(&paths, &instance, &installed, &http, &progress)
            {
                fail(format!("ERRO ao instalar natives: {err}"));
                return;
            }
            progress("Natives instaladas.".to_string());
            let java = match &instance.java_path {
                Some(path) => PathBuf::from(path),
                None => match &java_override {
                    Some(path) => PathBuf::from(path),
                    None => {
                        let major = instance
                            .java_major_override
                            .unwrap_or_else(|| installed.plan.java_major.unwrap_or(17));
                        progress(format!("Buscando JVM gerenciada (major {major})…"));
                        match fogueira_core::java::ensure_java(
                            &paths,
                            &http,
                            major,
                            java_provider.as_deref(),
                        ) {
                            Ok(path) => path,
                            Err(err) => {
                                progress(format!(
                                    "JVM gerenciada falhou ({err}); usando 'java' do sistema."
                                ));
                                default_java()
                            }
                        }
                    }
                },
            };
            let memory = instance.memory_max_mb.unwrap_or(global_memory);
            let spec = build_launch(&paths, &instance, &account, &installed, java, memory);
            let _ = tx.send(InstallEvent::Done(Ok(spec)));
        });
    }

    fn pump_console(&mut self) {
        let mut fresh: Vec<String> = Vec::new();
        let mut finished: Option<i32> = None;
        if let Some(handle) = &mut self.handle {
            fresh = handle.lines();
            finished = handle.try_wait();
            if finished.is_some() {
                fresh.extend(handle.lines());
            }
        }
        for line in fresh {
            self.log(line);
        }
        if let Some(code) = finished {
            self.handle = None;
            self.status = format!("Jogo encerrado (código {code}).");
            self.log(self.status.clone());
        }
    }

    fn drain_install(&mut self) {
        let events: Vec<InstallEvent> = match &self.install_rx {
            Some(rx) => rx.try_iter().collect(),
            None => return,
        };
        let mut done: Option<Result<fogueira_core::minecraft::LaunchSpec, String>> = None;
        for event in events {
            match event {
                InstallEvent::Progress(message) => {
                    self.status = message.clone();
                    self.log(message);
                }
                InstallEvent::Done(result) => done = Some(result),
            }
        }
        let Some(result) = done else {
            return;
        };
        self.install_rx = None;
        match result {
            Ok(spec) => {
                self.log(format!("Java: {}", spec.program.display()));
                self.log(format!(
                    "Comando: {} {}",
                    spec.program.display(),
                    spec.args.join(" ")
                ));
                match spawn(&spec) {
                    Ok(handle) => {
                        self.handle = Some(handle);
                        self.status = "Jogando…".to_string();
                        self.log(self.status.clone());
                    }
                    Err(err) => {
                        self.status = format!("Falha ao iniciar o jogo: {err}");
                        self.log(format!("ERRO ao iniciar o jogo: {err}"));
                    }
                }
            }
            Err(message) => {
                self.status = message.clone();
                self.log(message);
            }
        }
    }

    fn drain_versions(&mut self) {
        let result = match &self.versions_rx {
            Some(rx) => rx.try_recv().ok(),
            None => None,
        };
        let Some(result) = result else {
            return;
        };
        self.versions_rx = None;
        match result {
            Ok(ids) => {
                self.available_versions = ids;
                self.versions_loaded = true;
                self.log(format!(
                    "{} versões carregadas.",
                    self.available_versions.len()
                ));
            }
            Err(err) => {
                self.log(format!("ERRO ao carregar versões: {err}"));
            }
        }
    }
}

pub(crate) fn subscription(_state: &App) -> Subscription<Message> {
    iced::time::every(Duration::from_millis(250)).map(|_| Message::Tick)
}

pub(crate) fn update(state: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::Navigate(page) => {
            state.page = page;
            state.version_picker_open = false;
            if page != Page::Instances {
                state.editing = None;
            }
        }
        Message::PlayerNameChanged(value) => state.player_name = value,
        Message::ProviderChanged(value) => state.java_provider = value,
        Message::InstanceNameChanged(value) => state.new_name = value,
        Message::OpenVersionPicker => {
            if !state.versions_loaded && state.versions_rx.is_none() {
                state.log("Carregando lista de versões…");
                let (tx, rx) = std::sync::mpsc::channel();
                state.versions_rx = Some(rx);
                std::thread::spawn(move || {
                    let http = default_client();
                    let result = (|| -> Result<Vec<String>, String> {
                        let game = fogueira_core::minecraft::FogoGame::mojang(http)
                            .map_err(|err| err.to_string())?;
                        let versions = game.versions().map_err(|err| err.to_string())?;
                        Ok(versions.iter().map(|version| version.id.clone()).collect())
                    })();
                    let _ = tx.send(result);
                });
            }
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
            state.log(format!("Versão escolhida: {id}"));
        }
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
                state.status = "Crie um usuário na página Conta primeiro.".to_string();
                state.log(state.status.clone());
                return Task::none();
            };
            let name = state.new_name.trim().to_string();
            let version = state.new_version.trim().to_string();
            if name.is_empty() || version.is_empty() {
                state.status = "Informe nome e versão da instância.".to_string();
                state.log(state.status.clone());
            } else {
                let instance = Instance::new(name, version, owner);
                match instance.save(&state.paths) {
                    Ok(()) => {
                        state.reload_instances();
                        state.selected = state
                            .instances
                            .iter()
                            .position(|item| item.id == instance.id);
                        state.loaded_instance = None;
                        state.sync_edit_fields();
                        state.status = "Instância criada.".to_string();
                        state.log(state.status.clone());
                    }
                    Err(err) => {
                        state.status = format!("Falha ao criar instância: {err}");
                        state.log(format!("Falha ao criar instância: {err}"));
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
        Message::Play => state.play_selected(),
        Message::Stop => {
            if let Some(handle) = &mut state.handle {
                match handle.kill() {
                    Ok(()) => {
                        state.status = "Encerrando o jogo…".to_string();
                        state.log(state.status.clone());
                    }
                    Err(err) => {
                        state.status = format!("Falha ao parar: {err}");
                        state.log(format!("Falha ao parar: {err}"));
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
            state.status = match state.settings.save(&state.paths) {
                Ok(()) => "Preferências salvas.".to_string(),
                Err(err) => format!("Falha ao salvar: {err}"),
            };
            state.log(state.status.clone());
        }
        Message::ClearConsole => state.console.clear(),
        Message::OpenLogs => {
            let dir = fogueira_core::logging::current_path()
                .and_then(|path| path.parent().map(|parent| parent.to_path_buf()))
                .unwrap_or_else(|| state.paths.logs());
            let _ = std::process::Command::new("explorer").arg(&dir).spawn();
            state.log(format!("Pasta de logs: {}", dir.display()));
        }
        Message::Tick => {
            state.pump_console();
            state.drain_install();
            state.drain_versions();
        }
        Message::Quit => return iced::exit(),
    }
    Task::none()
}

pub(crate) fn view(state: &App) -> Element<'_, Message> {
    let header = container(
        row![
            image(state.logo.clone()).width(40).height(40),
            text("Fogueira").size(28),
            text("Launcher de Minecraft — contas offline").size(16),
            Space::with_width(Length::Fill),
            button(text("X").size(18)).on_press(Message::Quit),
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center),
    )
    .padding(10);

    let mut nav = column![].spacing(8).padding(12).width(Length::Fixed(200.0));
    for page in Page::ALL {
        let label = if state.page == page {
            format!("▶ {}", page.label())
        } else {
            page.label().to_string()
        };
        nav = nav.push(
            button(text(label).size(17))
                .on_press(Message::Navigate(page))
                .width(Length::Fill),
        );
    }
    let nav = column![nav, Space::with_height(Length::Fill)];

    let content: Element<'_, Message> = if state.version_picker_open {
        crate::ui::version_picker::version_picker_page(state)
    } else {
        match state.page {
            Page::Home => crate::ui::home::home_page(state),
            Page::Instances => crate::ui::instances::instances_page(state),
            Page::Account => crate::ui::account::account_page(state),
            Page::Settings => crate::ui::settings::settings_page(state),
            Page::Console => crate::ui::console::console_page(state),
        }
    };

    let body = row![
        container(nav).height(Length::Fill),
        vertical_rule(1),
        container(content)
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .height(Length::Fill);

    let footer = container(
        row![
            text(state.status.clone()),
            Space::with_width(Length::Fill),
            text(format!("dados: {}", state.paths.root().display())),
        ]
        .spacing(12),
    )
    .padding(8);

    column![header, horizontal_rule(1), body, horizontal_rule(1), footer].into()
}
