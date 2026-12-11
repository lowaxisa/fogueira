//! Mensagens e eventos da GUI iced (`Message`, canais de job, `poll`).
//! Extraído de `app/mod.rs`: responsabilidade única — tipos de mensagem.

use uuid::Uuid;

use super::Page;
use fogueira_core::languages::Language;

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
    SelectInstance(String),
    SaveInstanceConfig,
    DeleteInstance(String),
    EditInstance(String),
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
