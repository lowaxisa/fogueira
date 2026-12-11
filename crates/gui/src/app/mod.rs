use std::time::Duration;

use iced::Subscription;
use iced::widget::image;
use uuid::Uuid;

use fogueira_core::accounts::{Account, AccountStore};
use fogueira_core::http::default_client;
use fogueira_core::instance::Instance;
use fogueira_core::languages::{Language, Text};
use fogueira_core::minecraft::launch::LaunchHandle;
use fogueira_core::paths::Paths;
use fogueira_core::settings::Settings;

use crate::fire_icon;

fn load_instances(paths: &Paths, owner: &str) -> Vec<Instance> {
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
    Explore,
    Content,
    Console,
    About,
}

impl Page {
    fn text(self) -> Text {
        match self {
            Page::Home => Text::NavHome,
            Page::Instances => Text::NavInstances,
            Page::Account => Text::NavAccount,
            Page::Settings => Text::NavSettings,
            Page::Explore => Text::NavExplore,
            Page::Content => Text::NavContent,
            Page::Console => Text::NavConsole,
            Page::About => Text::NavAbout,
        }
    }

    const ALL: [Page; 8] = [
        Page::Home,
        Page::Instances,
        Page::Account,
        Page::Settings,
        Page::Explore,
        Page::Content,
        Page::Console,
        Page::About,
    ];
}

/// Exclusão aguardando confirmação: os botões Excluir só pedem a
/// confirmação; a ação real roda em `ConfirmDelete`.
#[derive(Debug, Clone)]
pub(crate) enum PendingDelete {
    User(Uuid, String),
    Instance(Uuid, String),
    Content(String, String),
}

impl PendingDelete {
    pub(crate) fn label(&self) -> &str {
        match self {
            PendingDelete::User(_, name)
            | PendingDelete::Instance(_, name)
            | PendingDelete::Content(_, name) => name,
        }
    }
}

/// Itens por página do Explorar (também é o `limit` da busca).
pub(crate) const EXPLORE_PAGE_SIZE: u64 = 20;

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Navigate(Page),
    PlayerNameChanged(String),
    ProviderChanged(String),
    InstanceNameChanged(String),
    OpenLoaderPicker,
    CloseLoaderPicker,
    LoaderSearchChanged(String),
    LoaderKindSelected(String),
    PickLoaderVersion(String),
    ExploreQueryChanged(String),
    ExploreKindChanged(String),
    ExploreSourceChanged(String),
    SearchClicked,
    ExplorePagePrev,
    ExplorePageNext,
    ProjectSelected(String),
    InstallContentVersion(String),
    RefreshContent,
    ToggleContent(String),
    DeleteContent(String),
    UpdateContent(String),
    OpenVersionPicker,
    CloseVersionPicker,
    VersionSearchChanged(String),
    PickVersion(String),
    EditNameChanged(String),
    EditJavaMajorChanged(String),
    EditJavaPathChanged(String),
    EditJavaArgsChanged(String),
    CreateUser,
    ActivateUser(Uuid),
    DeleteUser(Uuid),
    OpenUserEditor(Uuid),
    CloseUserEditor,
    RegenerateUuidV3(Uuid),
    RegenerateUuidV4(Uuid),
    CustomUuidChanged(String),
    SetCustomUuid,
    CreateInstance,
    SelectInstance(Uuid),
    SaveInstanceConfig,
    DeleteInstance(Uuid),
    EditInstance(Uuid),
    CloseEditor,
    Play,
    Stop,
    SaveSettings,
    ForceRecreateDrivers,
    ForceRecreateLanguages,
    ToggleShowUuid,
    ConfirmDelete,
    CancelDelete,
    OpenLanguagePicker,
    CloseLanguagePicker,
    LanguageSearchChanged(String),
    PickLanguage(Language),
    ClearConsole,
    AboutScrolled(f32),
    OpenLogs,
    Tick,
    WindowMinimize,
    WindowToggleMaximize,
    WindowToggleFullscreen,
    WindowDragStart,
    Quit,
}

pub(crate) enum InstallEvent {
    Progress(u64, String),
    Done(u64, Result<fogueira_core::minecraft::LaunchSpec, String>),
}

/// Canal da lista de versões do jogo: `(ids, última release)`.
pub(crate) type VersionsResult = Result<(Vec<String>, Option<String>), String>;

pub(crate) type LoaderVersionsResult = Result<Vec<String>, String>;
pub(crate) type SearchChannelResult = Result<fogueira_core::sources::SearchResults, String>;
pub(crate) type ProjectVersionsResult = Result<Vec<fogueira_core::sources::ProjectVersion>, String>;
pub(crate) type ContentScanResult =
    Result<Vec<fogueira_core::content::scan::InstalledContent>, String>;

pub(crate) enum ContentEvent {
    Progress(u64, String),
    Done(u64, Result<String, String>),
}

/// Resultado de uma sondagem não-bloqueante de canal de job.
///
/// `Dead` = remetente caiu sem enviar (thread panickedou): o dreno deve
/// limpar o `rx` para não travar respawns para sempre atrás da guarda
/// `rx.is_some()`.
pub(crate) enum Poll<T> {
    Ready(T),
    Pending,
    Dead,
}

pub(crate) fn poll<T>(rx: &std::sync::mpsc::Receiver<T>) -> Poll<T> {
    match rx.try_recv() {
        Ok(value) => Poll::Ready(value),
        Err(std::sync::mpsc::TryRecvError::Empty) => Poll::Pending,
        Err(std::sync::mpsc::TryRecvError::Disconnected) => Poll::Dead,
    }
}

pub(crate) struct App {
    pub(crate) paths: Paths,
    pub(crate) settings: Settings,
    pub(crate) status: String,
    pub(crate) page: Page,
    pub(crate) accounts: Vec<Account>,
    /// Usuário ativo pelo **nome literal** (chave de `users/<username>/`).
    pub(crate) active_user: Option<String>,
    pub(crate) player_name: String,
    pub(crate) java_provider: String,
    pub(crate) new_name: String,
    pub(crate) new_version: String,
    pub(crate) new_loader: String,
    pub(crate) edit_loader: String,
    pub(crate) version_picker_open: bool,
    pub(crate) version_search: String,
    pub(crate) available_versions: Vec<String>,
    pub(crate) versions_loaded: bool,
    pub(crate) loader_picker_open: bool,
    pub(crate) loader_search: String,
    pub(crate) loader_kind: String,
    pub(crate) available_loader_versions: Vec<String>,
    pub(crate) loader_versions_loaded_key: String,
    pub(crate) loader_versions_rx: Option<std::sync::mpsc::Receiver<(u64, LoaderVersionsResult)>>,
    pub(crate) explore_query: String,
    pub(crate) explore_kind: String,
    pub(crate) explore_source: String,
    pub(crate) explore_results: Vec<fogueira_core::sources::SearchHit>,
    /// Total de hits da última busca (base do `1/5` da paginação).
    pub(crate) explore_total: u64,
    /// Offset atual da paginação do Explorar (múltiplo de `EXPLORE_PAGE_SIZE`).
    pub(crate) explore_offset: u64,
    pub(crate) explore_selected: Option<String>,
    pub(crate) explore_versions: Vec<fogueira_core::sources::ProjectVersion>,
    pub(crate) search_rx: Option<std::sync::mpsc::Receiver<(u64, SearchChannelResult)>>,
    pub(crate) project_versions_rx: Option<std::sync::mpsc::Receiver<(u64, ProjectVersionsResult)>>,
    pub(crate) content_rx: Option<std::sync::mpsc::Receiver<ContentEvent>>,
    pub(crate) installed_content: Vec<fogueira_core::content::scan::InstalledContent>,
    /// Versão nova encontrada pela checagem pós-scan, por chave de conteúdo
    /// (`subdir/filename` → `version_id`). Botão Atualizar só existe aqui.
    pub(crate) content_updates: std::collections::HashMap<String, String>,
    pub(crate) content_update_rx:
        Option<std::sync::mpsc::Receiver<(u64, std::collections::HashMap<String, String>)>>,
    pub(crate) content_update_gen: u64,
    /// Exclusão pedida, aguardando confirmação (nenhuma sem ela).
    pub(crate) pending_delete: Option<PendingDelete>,
    /// UUID visível na subpágina de edição do usuário (toggle; censurado
    /// de novo ao sair dela ou da página Conta).
    pub(crate) show_uuid: bool,
    /// Usuário sendo editado na subpágina de Conta (por id interno).
    pub(crate) editing_user: Option<Uuid>,
    pub(crate) content_scan_rx: Option<std::sync::mpsc::Receiver<(u64, ContentScanResult)>>,
    /// Geração monotônica dos jobs (tokens anti-resultado-obsoleto) e a
    /// geração esperada de cada canal.
    pub(crate) job_gen: u64,
    pub(crate) versions_gen: u64,
    pub(crate) loader_versions_gen: u64,
    pub(crate) search_gen: u64,
    pub(crate) project_versions_gen: u64,
    pub(crate) install_gen: u64,
    pub(crate) content_gen: u64,
    pub(crate) content_scan_gen: u64,
    /// Instância capturada pelo scan em voo (descarta resultado trocado).
    pub(crate) content_scan_instance: Option<Uuid>,
    /// Rascunho do UUID personalizado (página Conta, usuário ativo).
    pub(crate) custom_uuid: String,
    pub(crate) driver_infos: Vec<fogueira_core::drivers::DriverInfo>,
    /// Registro vivo (rotinas periódicas no Tick; recarregado junto com
    /// `driver_infos`).
    pub(crate) drivers: Option<fogueira_core::drivers::DriverRegistry>,
    pub(crate) language: Language,
    /// Idiomas descobertos em `languages/` (meta de cada JSON; sem
    /// nenhum nome conhecido pelo core).
    pub(crate) languages: Vec<Language>,
    /// Mapa `Text -> String` convertido dos `languages/*.json` no boot/troca.
    pub(crate) texts: std::collections::HashMap<Text, String>,
    pub(crate) language_picker_open: bool,
    pub(crate) language_search: String,
    pub(crate) last_console_line: Option<String>,
    pub(crate) repeat_count: usize,
    pub(crate) instances: Vec<Instance>,
    pub(crate) selected: Option<usize>,
    pub(crate) loaded_instance: Option<Uuid>,
    pub(crate) edit_name: String,
    pub(crate) edit_version: String,
    pub(crate) editing: Option<Uuid>,
    pub(crate) edit_java_major: String,
    pub(crate) edit_java_path: String,
    pub(crate) edit_java_args: String,
    pub(crate) console: Vec<String>,
    /// Offset Y (px) do scroll da página Sobre — renderiza só a janela
    /// de linhas visível (o texto inteiro travava o layout).
    pub(crate) about_offset_y: f32,
    pub(crate) handle: Option<LaunchHandle>,
    pub(crate) install_rx: Option<std::sync::mpsc::Receiver<InstallEvent>>,
    pub(crate) versions_rx: Option<std::sync::mpsc::Receiver<(u64, VersionsResult)>>,
    pub(crate) logo: image::Handle,
    /// Glifo do botão de maximizar do header (maximizado ou não).
    pub(crate) window_maximized: bool,
    /// Tela cheia (F11): os botões da janela do header somem.
    pub(crate) window_fullscreen: bool,
}

impl Default for App {
    fn default() -> Self {
        let paths = Paths::resolve().unwrap_or_else(|_| Paths::with_root("."));
        let _ = fogueira_core::logging::init(&paths);
        let _ = fogueira_core::boot::ensure_defaults(&paths);
        let store = AccountStore::load(&paths).unwrap_or_default();
        let active_user = store.active;
        // Configurações **do usuário ativo** (sem conta: legado da raiz).
        let settings = Settings::load_for(&paths, active_user.as_deref()).unwrap_or_default();
        let languages = fogueira_core::languages::available_languages(&paths);
        let language = fogueira_core::languages::resolve_language(&languages, &settings.language);
        let instances = match &active_user {
            Some(owner) => load_instances(&paths, owner),
            None => Vec::new(),
        };
        let selected = if instances.is_empty() { None } else { Some(0) };
        let java_provider = settings.java_provider.clone().unwrap_or_default();
        let drivers = fogueira_core::drivers::DriverRegistry::load(&paths, default_client()).ok();
        let driver_infos = drivers
            .as_ref()
            .map(|registry| registry.infos())
            .unwrap_or_default();
        let texts = fogueira_core::languages::dictionary(&paths, &language);
        let ready_status = fogueira_core::languages::tr(Text::StatusReady, &texts).to_string();
        let (pixels, size) = fire_icon(64);
        let default_loader_kind = driver_infos
            .iter()
            .find(|info| info.is_default && info.capabilities.iter().any(|cap| cap == "loader"))
            .or_else(|| {
                driver_infos
                    .iter()
                    .find(|info| info.capabilities.iter().any(|cap| cap == "loader"))
            })
            .map(|info| info.id.clone())
            .unwrap_or_default();
        let mut app = Self {
            paths,
            settings,
            status: ready_status,
            page: Page::Home,
            accounts: store.accounts,
            active_user,
            player_name: "Player".to_string(),
            java_provider,
            new_name: "Vanilla".to_string(),
            new_version: String::new(),
            new_loader: String::new(),
            edit_loader: String::new(),
            version_picker_open: false,
            version_search: String::new(),
            available_versions: Vec::new(),
            versions_loaded: false,
            loader_picker_open: false,
            loader_search: String::new(),
            loader_kind: default_loader_kind,
            available_loader_versions: Vec::new(),
            loader_versions_loaded_key: String::new(),
            loader_versions_rx: None,
            explore_query: String::new(),
            explore_kind: "mod".to_string(),
            explore_source: String::new(),
            explore_results: Vec::new(),
            explore_total: 0,
            explore_offset: 0,
            explore_selected: None,
            explore_versions: Vec::new(),
            search_rx: None,
            project_versions_rx: None,
            content_rx: None,
            installed_content: Vec::new(),
            content_updates: std::collections::HashMap::new(),
            content_update_rx: None,
            content_update_gen: 0,
            pending_delete: None,
            show_uuid: false,
            editing_user: None,
            content_scan_rx: None,
            job_gen: 0,
            versions_gen: 0,
            loader_versions_gen: 0,
            search_gen: 0,
            project_versions_gen: 0,
            install_gen: 0,
            content_gen: 0,
            content_scan_gen: 0,
            content_scan_instance: None,
            custom_uuid: String::new(),
            driver_infos,
            drivers,
            language,
            languages,
            texts,
            language_picker_open: false,
            language_search: String::new(),
            last_console_line: None,
            repeat_count: 0,
            instances,
            selected,
            loaded_instance: None,
            edit_name: String::new(),
            edit_version: String::new(),
            editing: None,
            edit_java_major: String::new(),
            edit_java_path: String::new(),
            edit_java_args: String::new(),
            console: Vec::new(),
            about_offset_y: 0.0,
            handle: None,
            install_rx: None,
            versions_rx: None,
            logo: image::Handle::from_rgba(size, size, pixels),
            window_maximized: false,
            window_fullscreen: false,
        };
        if let Some(first) = app.driver_infos.iter().find(|info| {
            info.capabilities
                .iter()
                .any(|capability| capability == "source")
        }) {
            app.explore_source = first.id.clone();
        }
        app.sync_edit_fields();
        app.spawn_game_versions();
        app.log(app.tr(Text::AppStarting));
        app.log(app.tr_repl(
            Text::AppDataRoot,
            &[("path", app.paths.root().display().to_string())],
        ));
        match &app.active_account() {
            Some(account) => {
                app.log(app.tr_repl(Text::AppUserActive, &[("name", account.username.clone())]))
            }
            None => app.log(app.tr(Text::AppNoUser)),
        }
        app.log(app.tr_repl(
            Text::AppInstancesLoaded,
            &[("count", app.instances.len().to_string())],
        ));
        app.log(app.tr_repl(
            Text::AppDriversLoaded,
            &[("count", app.driver_infos.len().to_string())],
        ));
        app
    }
}

impl App {
    fn log(&mut self, line: impl Into<String>) {
        let line = line.into();
        if line.starts_with("ERRO") || line.starts_with("ERROR") {
            fogueira_core::logging::error(line.clone());
        } else {
            fogueira_core::logging::info(line.clone());
        }
        if self.last_console_line.as_deref() == Some(line.as_str()) {
            self.repeat_count += 1;
            if self.repeat_count >= 50 {
                let note = self.tr_repl(
                    Text::LogRepeated,
                    &[("count", self.repeat_count.to_string())],
                );
                self.console.push(note.clone());
                self.last_console_line = Some(note);
                self.repeat_count = 0;
                self.trim_console();
            }
            return;
        }
        self.last_console_line = Some(line.clone());
        self.repeat_count = 0;
        // Sanitiza uma vez na entrada (não por frame na view).
        self.console.push(crate::ui::safe_text(&line));
        self.trim_console();
    }
    /// Define a mensagem de status e grava a mesma linha no console/log.
    fn say(&mut self, message: String) {
        self.status = message.clone();
        self.log(message);
    }

    fn trim_console(&mut self) {
        if self.console.len() > 500 {
            let excess = self.console.len() - 500;
            self.console.drain(..excess);
        }
    }
    pub(crate) fn active_account(&self) -> Option<Account> {
        let name = self.active_user.as_ref()?;
        self.accounts
            .iter()
            .find(|account| account.username == *name)
            .cloned()
    }
    /// Próximo token de geração para um job novo.
    pub(crate) fn next_gen(&mut self) -> u64 {
        self.job_gen += 1;
        self.job_gen
    }

    /// Zera resultados e paginação do Explorar (nova busca, troca de
    /// fonte/categoria, troca de instância, saída da página).
    pub(crate) fn reset_explore(&mut self) {
        self.explore_results.clear();
        self.explore_total = 0;
        self.explore_offset = 0;
        self.explore_selected = None;
        self.explore_versions.clear();
        self.search_rx = None;
        self.project_versions_rx = None;
    }

    /// Recarrega `driver_infos` do disco (drivers novos/alterados sem
    /// reiniciar). Falha de leitura mantém o snapshot anterior.
    pub(crate) fn refresh_driver_infos(&mut self) {
        let Ok(registry) =
            fogueira_core::drivers::DriverRegistry::load(&self.paths, default_client())
        else {
            return;
        };
        self.driver_infos = registry.infos();
        self.drivers = Some(registry);
        if !self
            .driver_infos
            .iter()
            .any(|info| info.id == self.explore_source)
        {
            self.explore_source = self
                .driver_infos
                .iter()
                .find(|info| info.capabilities.iter().any(|cap| cap == "source"))
                .map(|info| info.id.clone())
                .unwrap_or_default();
        }
        let loader_ok = self.driver_infos.iter().any(|info| {
            info.id == self.loader_kind && info.capabilities.iter().any(|cap| cap == "loader")
        });
        if !loader_ok {
            self.loader_kind = self
                .driver_infos
                .iter()
                .find(|info| info.is_default && info.capabilities.iter().any(|cap| cap == "loader"))
                .or_else(|| {
                    self.driver_infos
                        .iter()
                        .find(|info| info.capabilities.iter().any(|cap| cap == "loader"))
                })
                .map(|info| info.id.clone())
                .unwrap_or_default();
        }
    }

    fn refresh_accounts(&mut self) {
        let store = AccountStore::load(&self.paths).unwrap_or_default();
        self.accounts = store.accounts;
        self.active_user = store.active;
        // Trocar de usuário troca as configurações (e o idioma) junto:
        // nada vaza de uma conta para outra.
        self.reload_settings_for_active();
        self.reload_instances();
    }
    /// Recarrega as preferências **do usuário ativo** (arquivo dele, ou os
    /// padrões) e reaplica idioma/provedor nos drafts da tela.
    fn reload_settings_for_active(&mut self) {
        let settings =
            Settings::load_for(&self.paths, self.active_user.as_deref()).unwrap_or_default();
        self.language =
            fogueira_core::languages::resolve_language(&self.languages, &settings.language);
        self.texts = fogueira_core::languages::dictionary(&self.paths, &self.language);
        self.java_provider = settings.java_provider.clone().unwrap_or_default();
        self.settings = settings;
    }
    fn reload_instances(&mut self) {
        // Preserva a seleção pelo id (índice é derivado): recarregar não
        // pode pular para a primeira instância sem motivo.
        let previous_id = self.selected_instance().map(|instance| instance.id);
        self.instances = match &self.active_user {
            Some(owner) => load_instances(&self.paths, owner),
            None => Vec::new(),
        };
        self.selected = previous_id
            .and_then(|id| self.instances.iter().position(|instance| instance.id == id))
            .or((!self.instances.is_empty()).then_some(0));
        self.loaded_instance = None;
        self.sync_edit_fields();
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
                self.edit_loader = if instance.loader.is_default() {
                    String::new()
                } else {
                    instance.loader.label()
                };
                self.edit_name = instance.name.clone();
                self.edit_version = instance.game_version.clone();
                self.edit_java_major = instance
                    .java_major_override
                    .map(|value| value.to_string())
                    .unwrap_or_default();
                self.edit_java_path = instance.java_path.clone().unwrap_or_default();
                self.edit_java_args = instance.java_args.join(" ");
            }
            None => {
                self.edit_loader.clear();
                self.edit_name.clear();
                self.edit_version.clear();
                self.edit_java_major.clear();
                self.edit_java_path.clear();
                self.edit_java_args.clear();
            }
        }
    }
    pub(crate) fn tr(&self, text: Text) -> String {
        fogueira_core::languages::tr(text, &self.texts).to_string()
    }

    /// O loader efetivo da instância (o escolhido ou o `default` do
    /// registro) declara `mods` no meta? Sem info de drivers, não
    /// bloqueia (falha de carga já é reportada em outro lugar).
    pub(crate) fn loader_supports_mods(
        &self,
        instance: &fogueira_core::instance::Instance,
    ) -> bool {
        let kind = if instance.loader.kind.is_empty() {
            self.driver_infos
                .iter()
                .find(|info| info.is_default && info.capabilities.iter().any(|cap| cap == "loader"))
                .map(|info| info.id.clone())
                .unwrap_or_default()
        } else {
            instance.loader.kind.clone()
        };
        self.driver_infos
            .iter()
            .find(|info| info.id == kind)
            .map(|info| info.supports_mods)
            .unwrap_or(true)
    }
    pub(crate) fn tr_repl(&self, text: Text, pairs: &[(&str, String)]) -> String {
        // Valores dinâmicos (nomes, paths, resultados) sanitizados p/
        // cobertura das fontes embutidas (ver ui::safe_text).
        let cleaned: Vec<(&str, String)> = pairs
            .iter()
            .map(|(key, value)| (*key, crate::ui::safe_text(value)))
            .collect();
        fogueira_core::languages::tr_repl(text, &self.texts, &cleaned)
    }
}

/// F11 entra/sai da tela cheia (tecla padrão universal para isso).
fn fullscreen_key(
    key: iced::keyboard::Key,
    _modifiers: iced::keyboard::Modifiers,
) -> Option<Message> {
    match key {
        iced::keyboard::Key::Named(iced::keyboard::key::Named::F11) => {
            Some(Message::WindowToggleFullscreen)
        }
        _ => None,
    }
}

pub(crate) fn subscription(_state: &App) -> Subscription<Message> {
    Subscription::batch([
        iced::time::every(Duration::from_millis(250)).map(|_| Message::Tick),
        iced::event::listen_with(|event, _status, _window| match event {
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                fullscreen_key(key, modifiers)
            }
            _ => None,
        }),
    ])
}

mod content_jobs;
mod fetch;
mod manage;
mod play;
mod update;
mod view;

pub(crate) use update::update;
pub(crate) use view::view;
