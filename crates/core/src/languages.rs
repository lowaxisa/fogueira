//! Textos da aplicação por idioma, tipados como enum sobre os JSONs.
//!
//! A **base são os arquivos** `languages/*.json` (semeados no boot a
//! partir de `assets/languages/`). O núcleo lê esses arquivos e os
//! converte para um mapa `HashMap<Text, String>`: cada variante de
//! [`Text`] (nome em inglês descrevendo onde o texto aparece) guarda
//! a chave do JSON, e a string vem do arquivo do idioma.
//!
//! Para adicionar um texto: nova variante + entrada nos dois JSONs.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use crate::error::{FogueiraError, Result};
use crate::paths::Paths;

/// Idioma da interface. O `id` é o arquivo em `languages/<id>.json` e
/// também o valor persistido em `settings.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    /// Inglês (padrão, base de fallback).
    #[default]
    English,
    /// Português brasileiro.
    PortugueseBrazil,
}

impl Language {
    /// Todos os idiomas disponíveis (lista do seletor).
    pub const ALL: [Language; 2] = [Language::English, Language::PortugueseBrazil];

    /// Nome de exibição (para o seletor de idioma).
    pub fn display_name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::PortugueseBrazil => "Português (Brasil)",
        }
    }

    /// Nome-base do arquivo JSON (`languages/<id>.json`).
    pub fn id(self) -> &'static str {
        match self {
            Language::English => "english",
            Language::PortugueseBrazil => "portuguese-brazil",
        }
    }

    /// Interpreta o valor de `settings.language` (aceita aliases legados
    /// `en`/`en-US`/`pt-BR`/etc.; desconhecido cai para o padrão).
    pub fn from_id(value: &str) -> Language {
        let lowered = value.trim().to_lowercase().replace('_', "-");
        match lowered.as_str() {
            "portuguese-brazil" | "portuguese" | "pt" | "pt-br" => Language::PortugueseBrazil,
            _ => Language::English,
        }
    }

    /// O idioma contém o texto de busca (nome de exibição ou id), sem caixa.
    pub fn matches_search(self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        q.is_empty() || self.display_name().to_lowercase().contains(&q) || self.id().contains(&q)
    }
}

/// Idioma configurado **do usuário ativo** (padrão: inglês). As
/// configurações são por usuário: sem conta ativa, vale o legado da raiz.
pub fn current_language(paths: &Paths) -> Language {
    let owner = crate::accounts::AccountStore::load(paths)
        .ok()
        .and_then(|store| store.active);
    let settings = crate::settings::Settings::load_for(paths, owner.as_deref()).unwrap_or_default();
    Language::from_id(&settings.language)
}

pub fn languages_dir(paths: &Paths) -> PathBuf {
    paths.root().join("languages")
}

const ENGLISH_JSON: &str = include_str!("../assets/languages/english.json");
const PORTUGUESE_BRAZIL_JSON: &str = include_str!("../assets/languages/portuguese-brazil.json");

const DEFAULT_FILES: [(&str, &str); 2] = [
    ("english.json", ENGLISH_JSON),
    ("portuguese-brazil.json", PORTUGUESE_BRAZIL_JSON),
];

/// Boot: escreve os JSONs default onde ainda faltarem (nunca sobrescreve).
/// Retorna quantos arquivos criou.
pub fn ensure_language_files(paths: &Paths) -> Result<usize> {
    let dir = languages_dir(paths);
    let mut created = 0usize;
    for (filename, contents) in DEFAULT_FILES {
        let dest = dir.join(filename);
        if dest.exists() {
            continue;
        }
        std::fs::create_dir_all(&dir).map_err(|e| FogueiraError::io(&dir, e))?;
        std::fs::write(&dest, contents).map_err(|e| FogueiraError::io(&dest, e))?;
        created += 1;
    }
    Ok(created)
}

fn read_language_file(paths: &Paths, lang: Language) -> BTreeMap<String, String> {
    let path = languages_dir(paths).join(format!("{}.json", lang.id()));
    let Ok(text) = std::fs::read_to_string(&path) else {
        return BTreeMap::new();
    };
    serde_json::from_str::<BTreeMap<String, String>>(&text).unwrap_or_default()
}

/// Lê os JSONs do disco e converte para o mapa tipado `Text -> String`
/// do idioma pedido (sobre a base em inglês: chave faltando cai para o EN).
pub fn dictionary(paths: &Paths, lang: Language) -> HashMap<Text, String> {
    let mut strings = read_language_file(paths, Language::English);
    if lang != Language::English {
        strings.extend(read_language_file(paths, lang));
    }
    strings
        .into_iter()
        .filter_map(|(key, value)| Text::from_key(&key).map(|text| (text, value)))
        .collect()
}

/// Texto de `text` no mapa do idioma; sem tradução, devolve a chave.
pub fn tr(text: Text, texts: &HashMap<Text, String>) -> &str {
    texts
        .get(&text)
        .map(String::as_str)
        .unwrap_or_else(|| text.key())
}

/// Como [`tr`], substituindo `{token}` pelos valores dados.
pub fn tr_repl(text: Text, texts: &HashMap<Text, String>, pairs: &[(&str, String)]) -> String {
    let mut out = tr(text, texts).to_string();
    for (token, value) in pairs {
        out = out.replace(&format!("{{{token}}}"), value);
    }
    out
}

/// Erro do núcleo já localizado no idioma configurado (`settings.json`).
/// Usar onde o chamador já tem `paths` — substitui `FogueiraError::msg(format!(...))`
/// com texto hardcoded.
pub fn err(paths: &Paths, text: Text, pairs: &[(&str, String)]) -> FogueiraError {
    FogueiraError::msg(tr_repl(
        text,
        &dictionary(paths, current_language(paths)),
        pairs,
    ))
}

/// Erro localizado sem `Paths` disponível (helpers puros, ex.: validação de
/// conta). Resolve a partir do JSON em inglês embutido (idioma padrão) —
/// os mesmos textos semeados no boot, então nunca mistura outro idioma.
pub fn err_default(text: Text, pairs: &[(&str, String)]) -> FogueiraError {
    let strings: BTreeMap<String, String> = serde_json::from_str(ENGLISH_JSON).unwrap_or_default();
    let texts: HashMap<Text, String> = strings
        .into_iter()
        .filter_map(|(key, value)| Text::from_key(&key).map(|found| (found, value)))
        .collect();
    FogueiraError::msg(tr_repl(text, &texts, pairs))
}

/// Um texto da aplicação (UI e progresso do núcleo), por local de uso.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Text {
    // -- nav.*
    NavHome,
    NavInstances,
    NavAccount,
    NavSettings,
    NavExplore,
    NavContent,
    NavConsole,
    NavAbout,
    // -- status.*
    StatusReady,
    StatusData,
    // -- common.*
    CommonDelete,
    CommonEdit,
    CommonConfirm,
    CommonCancel,
    // -- delete.*
    DeleteConfirmTitle,
    DeleteConfirmDesc,
    // -- version.*
    VersionButton,
    // -- loader.*
    LoaderButton,
    // -- home.*
    HomeTitle,
    HomeUserLine,
    HomeNoUser,
    HomeInstanceLine,
    HomeJavaLine,
    HomeNoInstance,
    HomePlay,
    HomeStop,
    HomeHintConsole,
    // -- instances.*
    InstancesTitle,
    InstancesOfUser,
    InstancesNeedUser,
    InstancesNameLabel,
    InstancesNamePh,
    InstancesVersionLabel,
    InstancesLoaderButton,
    InstancesCreate,
    InstancesEmpty,
    InstancesRow,
    // -- edit.*
    EditTitle,
    EditEditing,
    EditName,
    EditNamePh,
    EditVersion,
    EditLoader,
    EditJavaMajor,
    EditJavaMajorPh,
    EditJavaPath,
    EditJavaPathPh,
    EditJavaArgs,
    EditJavaArgsPh,
    EditHint,
    EditSave,
    EditBack,
    // -- account.*
    AccountTitle,
    AccountNewUser,
    AccountNamePh,
    AccountCreate,
    AccountExisting,
    AccountNone,
    AccountActiveLine,
    AccountActiveLineShort,
    AccountNoneActive,
    AccountShowUuid,
    AccountHideUuid,
    AccountCustomUuidPh,
    AccountSetUuid,
    AccountActivateUser,
    AccountUuidGenV3,
    AccountUuidGenV4,
    AccountUuidCustom,
    AccountRegenerateV3,
    AccountRegenerateV4,
    // -- settings.*
    SettingsTitle,
    SettingsHint,
    SettingsProvider,
    SettingsProviderPh,
    SettingsProviderDefaultHint,
    SettingsSave,
    SettingsForceDrivers,
    SettingsForceDriversHint,
    // -- console.*
    ConsoleTitle,
    ConsoleClear,
    ConsoleOpenLogs,
    ConsoleLogFile,
    ConsoleEmpty,
    // -- explore.*
    ExploreTitle,
    ExploreSearchPh,
    ExploreSearch,
    ExploreDestNone,
    ExploreDestLine,
    ExploreEmptyResults,
    ExploreVersionsTitle,
    ExploreVersionsEmpty,
    ExploreInstall,
    ExploreKindMod,
    ExploreKindResourcepack,
    ExploreKindShader,
    ExploreKindDatapack,
    ExploreKindModpack,
    ExploreResultLine,
    ExplorePagePrev,
    ExplorePageNext,
    ExplorePageInfo,
    // -- picker.*
    PickerVersionTitle,
    PickerSearchPh,
    PickerCancel,
    PickerCount,
    PickerNone,
    PickerFailed,
    // -- loader_picker.*
    LoaderPickerTitle,
    LoaderPickerSearchPh,
    LoaderPickerCount,
    LoaderPickerLoading,
    LoaderPickerNone,
    // -- content.*
    ContentTitle,
    ContentRefresh,
    ContentCount,
    ContentEmpty,
    ContentToggleOn,
    ContentToggleOff,
    ContentUpdate,
    ContentStatusOn,
    ContentStatusOff,
    ContentLine,
    ContentOutdated,
    // -- core.*
    CoreInstallPreparing,
    CoreInstallClientCache,
    CoreInstallClientCached,
    CoreInstallCopyToInstance,
    CoreProgressLibraries,
    CoreProgressAssets,
    CoreInstallAssetsIndex,
    CoreNatives,
    CoreLoaderDownloadLibrary,
    CoreLoaderDownloadFile,
    CoreLoaderProcessor,
    CoreContentInstalling,
    CoreModpackDownloading,
    CoreModpackFile,
    // -- core.error.*
    CoreErrorRequiredField,
    CoreErrorDriverLoad,
    CoreErrorDriverMeta,
    CoreErrorDriverCall,
    CoreErrorUsernameLength,
    CoreErrorUsernameChars,
    CoreErrorNoGameDriver,
    CoreErrorAssetsTemplate,
    CoreErrorNativesDownload,
    CoreErrorNativesSha1,
    CoreErrorOpenZip,
    CoreErrorZipEntry,
    CoreErrorRuntimeDownload,
    CoreErrorRuntimeSha256,
    CoreErrorRuntimeFormat,
    CoreErrorRuntimeTar,
    CoreErrorRuntimeNoExe,
    CoreErrorRuntimeNoDriver,
    CoreErrorRuntimeNone,
    CoreErrorRuntimeNoChecksum,
    CoreErrorManifestOpen,
    CoreErrorManifestMissing,
    CoreErrorManifestRead,
    CoreErrorManifestNoMainClass,
    CoreErrorProcessorJar,
    CoreErrorProcessorRun,
    CoreErrorProcessorExit,
    CoreErrorLaunchKill,
    CoreErrorLaunchStart,
    CoreErrorModpackDownload,
    CoreErrorModpackSha1,
    CoreErrorModpackOpen,
    CoreErrorModpackIndexMissing,
    CoreErrorModpackIndexRead,
    CoreErrorModpackNoMinecraft,
    CoreErrorModpackNoDownload,
    CoreErrorModpackEntry,
    CoreErrorSourceNoDownload,
    CoreErrorInvalidFilename,
    CoreErrorInvalidPath,
    // -- app.*
    AppStarting,
    AppDataRoot,
    AppUserActive,
    AppNoUser,
    AppInstancesLoaded,
    AppDriversLoaded,
    // -- log.*
    LogRepeated,
    // -- common.*
    CommonVanilla,
    // -- home.*
    HomeJavaDefault,
    // -- console.*
    ConsoleNoLog,
    // -- explore.*
    ExploreNoSource,
    // -- loader_picker.*
    LoaderPickerNoDrivers,
    // -- settings.*
    SettingsLanguage,
    SettingsLanguageHint,
    SettingsNoLanguages,
    // -- msg.*
    MsgUserActivated,
    MsgSaveFailed,
    MsgDeleteUserFailed,
    MsgUserDeleted,
    MsgUserInvalid,
    MsgUserExists,
    MsgUserCreatedActive,
    MsgSaveUserFailed,
    MsgInvalidNumber,
    MsgInstanceRequired,
    MsgLoaderInvalid,
    MsgSelectInstance,
    MsgInstanceSaved,
    MsgInstanceNotFound,
    MsgInstanceDeleted,
    MsgDeleteInstanceFailed,
    MsgGameRunning,
    MsgInstallInProgress,
    MsgNoUserToPlay,
    // -- app.*
    AppPlayInstallingVersion,
    // -- msg.*
    MsgInstallVersionFailed,
    MsgVersionInstalled,
    MsgInstallNativesFailed,
    MsgNativesInstalled,
    MsgJavaSearching,
    MsgJavaFallback,
    MsgLoadDriversFailed,
    MsgLoaderDriverMissing,
    MsgLoaderPlanLoading,
    MsgLoaderInstalling,
    MsgLoaderInstallFailed,
    MsgLoaderPlanFailed,
    MsgGameExited,
    MsgJavaPath,
    MsgLaunchCommand,
    MsgPlaying,
    MsgGameStartFailed,
    MsgLoadingVersionsList,
    MsgNoGameDriver,
    MsgVersionsLoaded,
    MsgLoadVersionsFailed,
    MsgLoadingLoaderVersions,
    MsgDriverNotFound,
    MsgLoaderVersionsLoaded,
    MsgLoadLoaderVersionsFailed,
    MsgSearchInProgress,
    MsgSearching,
    MsgSourceNotFound,
    MsgSearchResults,
    MsgSearchFailed,
    MsgProjectVersionsLoaded,
    MsgDownloadInProgress,
    MsgVersionNotFound,
    MsgSelectInstanceInstances,
    MsgVersionNoFile,
    MsgModpackNoUser,
    MsgModpackInstalledInstance,
    MsgInstallModpackFailed,
    MsgContentInstalled,
    MsgInstallContentFailed,
    MsgSelectInstanceForContent,
    MsgContentLoaded,
    MsgLoadContentFailed,
    MsgContentActivated,
    MsgContentDeactivated,
    MsgToggleContentFailed,
    MsgContentDeleted,
    MsgDeleteContentFailed,
    MsgNoProvenance,
    MsgProvenanceIncomplete,
    MsgSourceMissing,
    MsgCheckUpdatesFailed,
    MsgAlreadyLatest,
    MsgNewVersionNoFile,
    MsgInstallUpdateFailed,
    MsgContentUpdated,
    MsgVersionChosen,
    MsgLoaderChosen,
    MsgCreateUserFirst,
    MsgInstanceNameVersionRequired,
    MsgInstanceCreated,
    MsgCreateInstanceFailed,
    MsgStoppingGame,
    MsgStopFailed,
    MsgSettingsSaved,
    MsgLogsFolder,
    MsgJobLost,
    MsgDriversRecreated,
    MsgRecreateDriversFailed,
    MsgCheckingUpdates,
    MsgUuidRegenerated,
    MsgUuidCustomSet,
    MsgInvalidUuid,
    MsgUserNotFound,
    // -- about.*
    AboutTitle,
    AboutVersion,
    AboutNote,
    AboutLicenses,
    // -- language_picker.*
    LanguagePickerTitle,
    LanguagePickerSearchPh,
    LanguagePickerCount,
}

impl Text {
    /// A chave deste texto nos JSONs de idioma.
    pub fn key(self) -> &'static str {
        match self {
            Text::NavHome => "nav.home",
            Text::NavInstances => "nav.instances",
            Text::NavAccount => "nav.account",
            Text::NavSettings => "nav.settings",
            Text::NavExplore => "nav.explore",
            Text::NavContent => "nav.content",
            Text::NavConsole => "nav.console",
            Text::NavAbout => "nav.about",
            Text::StatusReady => "status.ready",
            Text::StatusData => "status.data",
            Text::CommonDelete => "common.delete",
            Text::CommonEdit => "common.edit",
            Text::CommonConfirm => "common.confirm",
            Text::CommonCancel => "common.cancel",
            Text::DeleteConfirmTitle => "delete.confirm_title",
            Text::DeleteConfirmDesc => "delete.confirm_desc",
            Text::VersionButton => "version.button",
            Text::LoaderButton => "loader.button",
            Text::HomeTitle => "home.title",
            Text::HomeUserLine => "home.user_line",
            Text::HomeNoUser => "home.no_user",
            Text::HomeInstanceLine => "home.instance_line",
            Text::HomeJavaLine => "home.java_line",
            Text::HomeNoInstance => "home.no_instance",
            Text::HomePlay => "home.play",
            Text::HomeStop => "home.stop",
            Text::HomeHintConsole => "home.hint_console",
            Text::InstancesTitle => "instances.title",
            Text::InstancesOfUser => "instances.of_user",
            Text::InstancesNeedUser => "instances.need_user",
            Text::InstancesNameLabel => "instances.name_label",
            Text::InstancesNamePh => "instances.name_ph",
            Text::InstancesVersionLabel => "instances.version_label",
            Text::InstancesLoaderButton => "instances.loader_button",
            Text::InstancesCreate => "instances.create",
            Text::InstancesEmpty => "instances.empty",
            Text::InstancesRow => "instances.row",
            Text::EditTitle => "edit.title",
            Text::EditEditing => "edit.editing",
            Text::EditName => "edit.name",
            Text::EditNamePh => "edit.name_ph",
            Text::EditVersion => "edit.version",
            Text::EditLoader => "edit.loader",
            Text::EditJavaMajor => "edit.java_major",
            Text::EditJavaMajorPh => "edit.java_major_ph",
            Text::EditJavaPath => "edit.java_path",
            Text::EditJavaPathPh => "edit.java_path_ph",
            Text::EditJavaArgs => "edit.java_args",
            Text::EditJavaArgsPh => "edit.java_args_ph",
            Text::EditHint => "edit.hint",
            Text::EditSave => "edit.save",
            Text::EditBack => "edit.back",
            Text::AccountTitle => "account.title",
            Text::AccountNewUser => "account.new_user",
            Text::AccountNamePh => "account.name_ph",
            Text::AccountCreate => "account.create",
            Text::AccountExisting => "account.existing",
            Text::AccountNone => "account.none",
            Text::AccountActiveLine => "account.active_line",
            Text::AccountActiveLineShort => "account.active_line_short",
            Text::AccountNoneActive => "account.none_active",
            Text::AccountShowUuid => "account.show_uuid",
            Text::AccountHideUuid => "account.hide_uuid",
            Text::AccountCustomUuidPh => "account.custom_uuid_ph",
            Text::AccountSetUuid => "account.set_uuid",
            Text::AccountActivateUser => "account.activate_user",
            Text::AccountUuidGenV3 => "account.uuid_gen_v3",
            Text::AccountUuidGenV4 => "account.uuid_gen_v4",
            Text::AccountUuidCustom => "account.uuid_custom",
            Text::AccountRegenerateV3 => "account.regenerate_v3",
            Text::AccountRegenerateV4 => "account.regenerate_v4",
            Text::SettingsTitle => "settings.title",
            Text::SettingsHint => "settings.hint",
            Text::SettingsProvider => "settings.provider",
            Text::SettingsProviderPh => "settings.provider_ph",
            Text::SettingsProviderDefaultHint => "settings.provider_default_hint",
            Text::SettingsSave => "settings.save",
            Text::SettingsForceDrivers => "settings.force_drivers",
            Text::SettingsForceDriversHint => "settings.force_drivers_hint",
            Text::ConsoleTitle => "console.title",
            Text::ConsoleClear => "console.clear",
            Text::ConsoleOpenLogs => "console.open_logs",
            Text::ConsoleLogFile => "console.log_file",
            Text::ConsoleEmpty => "console.empty",
            Text::ExploreTitle => "explore.title",
            Text::ExploreSearchPh => "explore.search_ph",
            Text::ExploreSearch => "explore.search",
            Text::ExploreDestNone => "explore.dest_none",
            Text::ExploreDestLine => "explore.dest_line",
            Text::ExploreEmptyResults => "explore.empty_results",
            Text::ExploreVersionsTitle => "explore.versions_title",
            Text::ExploreVersionsEmpty => "explore.versions_empty",
            Text::ExploreInstall => "explore.install",
            Text::ExploreKindMod => "explore.kind.mod",
            Text::ExploreKindResourcepack => "explore.kind.resourcepack",
            Text::ExploreKindShader => "explore.kind.shader",
            Text::ExploreKindDatapack => "explore.kind.datapack",
            Text::ExploreKindModpack => "explore.kind.modpack",
            Text::ExploreResultLine => "explore.result_line",
            Text::ExplorePagePrev => "explore.page_prev",
            Text::ExplorePageNext => "explore.page_next",
            Text::ExplorePageInfo => "explore.page_info",
            Text::PickerVersionTitle => "picker.version_title",
            Text::PickerSearchPh => "picker.search_ph",
            Text::PickerCancel => "picker.cancel",
            Text::PickerCount => "picker.count",
            Text::PickerNone => "picker.none",
            Text::PickerFailed => "picker.failed",
            Text::LoaderPickerTitle => "loader_picker.title",
            Text::LoaderPickerSearchPh => "loader_picker.search_ph",
            Text::LoaderPickerCount => "loader_picker.count",
            Text::LoaderPickerLoading => "loader_picker.loading",
            Text::LoaderPickerNone => "loader_picker.none",
            Text::ContentTitle => "content.title",
            Text::ContentRefresh => "content.refresh",
            Text::ContentCount => "content.count",
            Text::ContentEmpty => "content.empty",
            Text::ContentToggleOn => "content.toggle_on",
            Text::ContentToggleOff => "content.toggle_off",
            Text::ContentUpdate => "content.update",
            Text::ContentStatusOn => "content.status_on",
            Text::ContentStatusOff => "content.status_off",
            Text::ContentLine => "content.line",
            Text::ContentOutdated => "content.outdated",
            Text::CoreInstallPreparing => "core.install.preparing",
            Text::CoreInstallClientCache => "core.install.client_cache",
            Text::CoreInstallClientCached => "core.install.client_cached",
            Text::CoreInstallCopyToInstance => "core.install.copy_to_instance",
            Text::CoreProgressLibraries => "core.progress.libraries",
            Text::CoreProgressAssets => "core.progress.assets",
            Text::CoreInstallAssetsIndex => "core.install.assets_index",
            Text::CoreNatives => "core.natives",
            Text::CoreLoaderDownloadLibrary => "core.loader.download_library",
            Text::CoreLoaderDownloadFile => "core.loader.download_file",
            Text::CoreLoaderProcessor => "core.loader.processor",
            Text::CoreContentInstalling => "core.content.installing",
            Text::CoreModpackDownloading => "core.modpack.downloading",
            Text::CoreModpackFile => "core.modpack.file",
            Text::CoreErrorRequiredField => "core.error.required_field",
            Text::CoreErrorDriverLoad => "core.error.driver_load",
            Text::CoreErrorDriverMeta => "core.error.driver_meta",
            Text::CoreErrorDriverCall => "core.error.driver_call",
            Text::CoreErrorUsernameLength => "core.error.username_length",
            Text::CoreErrorUsernameChars => "core.error.username_chars",
            Text::CoreErrorNoGameDriver => "core.error.no_game_driver",
            Text::CoreErrorAssetsTemplate => "core.error.assets_template",
            Text::CoreErrorNativesDownload => "core.error.natives_download",
            Text::CoreErrorNativesSha1 => "core.error.natives_sha1",
            Text::CoreErrorOpenZip => "core.error.open_zip",
            Text::CoreErrorZipEntry => "core.error.zip_entry",
            Text::CoreErrorRuntimeDownload => "core.error.runtime_download",
            Text::CoreErrorRuntimeSha256 => "core.error.runtime_sha256",
            Text::CoreErrorRuntimeFormat => "core.error.runtime_format",
            Text::CoreErrorRuntimeTar => "core.error.runtime_tar",
            Text::CoreErrorRuntimeNoExe => "core.error.runtime_no_exe",
            Text::CoreErrorRuntimeNoDriver => "core.error.runtime_no_driver",
            Text::CoreErrorRuntimeNone => "core.error.runtime_none",
            Text::CoreErrorRuntimeNoChecksum => "core.error.runtime_no_checksum",
            Text::CoreErrorManifestOpen => "core.error.manifest_open",
            Text::CoreErrorManifestMissing => "core.error.manifest_missing",
            Text::CoreErrorManifestRead => "core.error.manifest_read",
            Text::CoreErrorManifestNoMainClass => "core.error.manifest_no_main_class",
            Text::CoreErrorProcessorJar => "core.error.processor_jar",
            Text::CoreErrorProcessorRun => "core.error.processor_run",
            Text::CoreErrorProcessorExit => "core.error.processor_exit",
            Text::CoreErrorLaunchKill => "core.error.launch_kill",
            Text::CoreErrorLaunchStart => "core.error.launch_start",
            Text::CoreErrorModpackDownload => "core.error.modpack_download",
            Text::CoreErrorModpackSha1 => "core.error.modpack_sha1",
            Text::CoreErrorModpackOpen => "core.error.modpack_open",
            Text::CoreErrorModpackIndexMissing => "core.error.modpack_index_missing",
            Text::CoreErrorModpackIndexRead => "core.error.modpack_index_read",
            Text::CoreErrorModpackNoMinecraft => "core.error.modpack_no_minecraft",
            Text::CoreErrorModpackNoDownload => "core.error.modpack_no_download",
            Text::CoreErrorModpackEntry => "core.error.modpack_entry",
            Text::CoreErrorSourceNoDownload => "core.error.source_no_download",
            Text::CoreErrorInvalidFilename => "core.error.invalid_filename",
            Text::CoreErrorInvalidPath => "core.error.invalid_path",
            Text::AppStarting => "app.starting",
            Text::AppDataRoot => "app.data_root",
            Text::AppUserActive => "app.user_active",
            Text::AppNoUser => "app.no_user",
            Text::AppInstancesLoaded => "app.instances_loaded",
            Text::AppDriversLoaded => "app.drivers_loaded",
            Text::LogRepeated => "log.repeated",
            Text::CommonVanilla => "common.vanilla",
            Text::HomeJavaDefault => "home.java_default",
            Text::ConsoleNoLog => "console.no_log",
            Text::ExploreNoSource => "explore.no_source",
            Text::LoaderPickerNoDrivers => "loader_picker.no_drivers",
            Text::SettingsLanguage => "settings.language",
            Text::SettingsLanguageHint => "settings.language_hint",
            Text::SettingsNoLanguages => "settings.no_languages",
            Text::MsgUserActivated => "msg.user_activated",
            Text::MsgSaveFailed => "msg.save_failed",
            Text::MsgDeleteUserFailed => "msg.delete_user_failed",
            Text::MsgUserDeleted => "msg.user_deleted",
            Text::MsgUserInvalid => "msg.user_invalid",
            Text::MsgUserExists => "msg.user_exists",
            Text::MsgUserCreatedActive => "msg.user_created_active",
            Text::MsgSaveUserFailed => "msg.save_user_failed",
            Text::MsgInvalidNumber => "msg.invalid_number",
            Text::MsgInstanceRequired => "msg.instance_required",
            Text::MsgLoaderInvalid => "msg.loader_invalid",
            Text::MsgSelectInstance => "msg.select_instance",
            Text::MsgInstanceSaved => "msg.instance_saved",
            Text::MsgInstanceNotFound => "msg.instance_not_found",
            Text::MsgInstanceDeleted => "msg.instance_deleted",
            Text::MsgDeleteInstanceFailed => "msg.delete_instance_failed",
            Text::MsgGameRunning => "msg.game_running",
            Text::MsgInstallInProgress => "msg.install_in_progress",
            Text::MsgNoUserToPlay => "msg.no_user_to_play",
            Text::AppPlayInstallingVersion => "app.play.installing_version",
            Text::MsgInstallVersionFailed => "msg.install_version_failed",
            Text::MsgVersionInstalled => "msg.version_installed",
            Text::MsgInstallNativesFailed => "msg.install_natives_failed",
            Text::MsgNativesInstalled => "msg.natives_installed",
            Text::MsgJavaSearching => "msg.java_searching",
            Text::MsgJavaFallback => "msg.java_fallback",
            Text::MsgLoadDriversFailed => "msg.load_drivers_failed",
            Text::MsgLoaderDriverMissing => "msg.loader_driver_missing",
            Text::MsgLoaderPlanLoading => "msg.loader_plan_loading",
            Text::MsgLoaderInstalling => "msg.loader_installing",
            Text::MsgLoaderInstallFailed => "msg.loader_install_failed",
            Text::MsgLoaderPlanFailed => "msg.loader_plan_failed",
            Text::MsgGameExited => "msg.game_exited",
            Text::MsgJavaPath => "msg.java_path",
            Text::MsgLaunchCommand => "msg.launch_command",
            Text::MsgPlaying => "msg.playing",
            Text::MsgGameStartFailed => "msg.game_start_failed",
            Text::MsgLoadingVersionsList => "msg.loading_versions_list",
            Text::MsgNoGameDriver => "msg.no_game_driver",
            Text::MsgVersionsLoaded => "msg.versions_loaded",
            Text::MsgLoadVersionsFailed => "msg.load_versions_failed",
            Text::MsgLoadingLoaderVersions => "msg.loading_loader_versions",
            Text::MsgDriverNotFound => "msg.driver_not_found",
            Text::MsgLoaderVersionsLoaded => "msg.loader_versions_loaded",
            Text::MsgLoadLoaderVersionsFailed => "msg.load_loader_versions_failed",
            Text::MsgSearchInProgress => "msg.search_in_progress",
            Text::MsgSearching => "msg.searching",
            Text::MsgSourceNotFound => "msg.source_not_found",
            Text::MsgSearchResults => "msg.search_results",
            Text::MsgSearchFailed => "msg.search_failed",
            Text::MsgProjectVersionsLoaded => "msg.project_versions_loaded",
            Text::MsgDownloadInProgress => "msg.download_in_progress",
            Text::MsgVersionNotFound => "msg.version_not_found",
            Text::MsgSelectInstanceInstances => "msg.select_instance_instances",
            Text::MsgVersionNoFile => "msg.version_no_file",
            Text::MsgModpackNoUser => "msg.modpack_no_user",
            Text::MsgModpackInstalledInstance => "msg.modpack_installed_instance",
            Text::MsgInstallModpackFailed => "msg.install_modpack_failed",
            Text::MsgContentInstalled => "msg.content_installed",
            Text::MsgInstallContentFailed => "msg.install_content_failed",
            Text::MsgSelectInstanceForContent => "msg.select_instance_for_content",
            Text::MsgContentLoaded => "msg.content_loaded",
            Text::MsgLoadContentFailed => "msg.load_content_failed",
            Text::MsgContentActivated => "msg.content_activated",
            Text::MsgContentDeactivated => "msg.content_deactivated",
            Text::MsgToggleContentFailed => "msg.toggle_content_failed",
            Text::MsgContentDeleted => "msg.content_deleted",
            Text::MsgDeleteContentFailed => "msg.delete_content_failed",
            Text::MsgNoProvenance => "msg.no_provenance",
            Text::MsgProvenanceIncomplete => "msg.provenance_incomplete",
            Text::MsgSourceMissing => "msg.source_missing",
            Text::MsgCheckUpdatesFailed => "msg.check_updates_failed",
            Text::MsgAlreadyLatest => "msg.already_latest",
            Text::MsgNewVersionNoFile => "msg.new_version_no_file",
            Text::MsgInstallUpdateFailed => "msg.install_update_failed",
            Text::MsgContentUpdated => "msg.content_updated",
            Text::MsgVersionChosen => "msg.version_chosen",
            Text::MsgLoaderChosen => "msg.loader_chosen",
            Text::MsgCreateUserFirst => "msg.create_user_first",
            Text::MsgInstanceNameVersionRequired => "msg.instance_name_version_required",
            Text::MsgInstanceCreated => "msg.instance_created",
            Text::MsgCreateInstanceFailed => "msg.create_instance_failed",
            Text::MsgStoppingGame => "msg.stopping_game",
            Text::MsgStopFailed => "msg.stop_failed",
            Text::MsgSettingsSaved => "msg.settings_saved",
            Text::MsgLogsFolder => "msg.logs_folder",
            Text::MsgJobLost => "msg.job_lost",
            Text::MsgDriversRecreated => "msg.drivers_recreated",
            Text::MsgRecreateDriversFailed => "msg.recreate_drivers_failed",
            Text::MsgCheckingUpdates => "msg.checking_updates",
            Text::MsgUuidRegenerated => "msg.uuid_regenerated",
            Text::MsgUuidCustomSet => "msg.uuid_custom_set",
            Text::MsgInvalidUuid => "msg.invalid_uuid",
            Text::MsgUserNotFound => "msg.user_not_found",
            Text::AboutTitle => "about.title",
            Text::AboutVersion => "about.version",
            Text::AboutNote => "about.note",
            Text::AboutLicenses => "about.licenses",
            Text::LanguagePickerTitle => "language_picker.title",
            Text::LanguagePickerSearchPh => "language_picker.search_ph",
            Text::LanguagePickerCount => "language_picker.count",
        }
    }

    /// Converte a chave do JSON para a variante (conversão na leitura).
    pub fn from_key(key: &str) -> Option<Text> {
        Some(match key {
            "nav.home" => Text::NavHome,
            "nav.instances" => Text::NavInstances,
            "nav.account" => Text::NavAccount,
            "nav.settings" => Text::NavSettings,
            "nav.explore" => Text::NavExplore,
            "nav.content" => Text::NavContent,
            "nav.console" => Text::NavConsole,
            "nav.about" => Text::NavAbout,
            "status.ready" => Text::StatusReady,
            "status.data" => Text::StatusData,
            "common.delete" => Text::CommonDelete,
            "common.edit" => Text::CommonEdit,
            "common.confirm" => Text::CommonConfirm,
            "common.cancel" => Text::CommonCancel,
            "delete.confirm_title" => Text::DeleteConfirmTitle,
            "delete.confirm_desc" => Text::DeleteConfirmDesc,
            "version.button" => Text::VersionButton,
            "loader.button" => Text::LoaderButton,
            "home.title" => Text::HomeTitle,
            "home.user_line" => Text::HomeUserLine,
            "home.no_user" => Text::HomeNoUser,
            "home.instance_line" => Text::HomeInstanceLine,
            "home.java_line" => Text::HomeJavaLine,
            "home.no_instance" => Text::HomeNoInstance,
            "home.play" => Text::HomePlay,
            "home.stop" => Text::HomeStop,
            "home.hint_console" => Text::HomeHintConsole,
            "instances.title" => Text::InstancesTitle,
            "instances.of_user" => Text::InstancesOfUser,
            "instances.need_user" => Text::InstancesNeedUser,
            "instances.name_label" => Text::InstancesNameLabel,
            "instances.name_ph" => Text::InstancesNamePh,
            "instances.version_label" => Text::InstancesVersionLabel,
            "instances.loader_button" => Text::InstancesLoaderButton,
            "instances.create" => Text::InstancesCreate,
            "instances.empty" => Text::InstancesEmpty,
            "instances.row" => Text::InstancesRow,
            "edit.title" => Text::EditTitle,
            "edit.editing" => Text::EditEditing,
            "edit.name" => Text::EditName,
            "edit.name_ph" => Text::EditNamePh,
            "edit.version" => Text::EditVersion,
            "edit.loader" => Text::EditLoader,
            "edit.java_major" => Text::EditJavaMajor,
            "edit.java_major_ph" => Text::EditJavaMajorPh,
            "edit.java_path" => Text::EditJavaPath,
            "edit.java_path_ph" => Text::EditJavaPathPh,
            "edit.java_args" => Text::EditJavaArgs,
            "edit.java_args_ph" => Text::EditJavaArgsPh,
            "edit.hint" => Text::EditHint,
            "edit.save" => Text::EditSave,
            "edit.back" => Text::EditBack,
            "account.title" => Text::AccountTitle,
            "account.new_user" => Text::AccountNewUser,
            "account.name_ph" => Text::AccountNamePh,
            "account.create" => Text::AccountCreate,
            "account.existing" => Text::AccountExisting,
            "account.none" => Text::AccountNone,
            "account.active_line" => Text::AccountActiveLine,
            "account.active_line_short" => Text::AccountActiveLineShort,
            "account.none_active" => Text::AccountNoneActive,
            "account.show_uuid" => Text::AccountShowUuid,
            "account.hide_uuid" => Text::AccountHideUuid,
            "account.custom_uuid_ph" => Text::AccountCustomUuidPh,
            "account.set_uuid" => Text::AccountSetUuid,
            "account.activate_user" => Text::AccountActivateUser,
            "account.uuid_gen_v3" => Text::AccountUuidGenV3,
            "account.uuid_gen_v4" => Text::AccountUuidGenV4,
            "account.uuid_custom" => Text::AccountUuidCustom,
            "account.regenerate_v3" => Text::AccountRegenerateV3,
            "account.regenerate_v4" => Text::AccountRegenerateV4,
            "settings.title" => Text::SettingsTitle,
            "settings.hint" => Text::SettingsHint,
            "settings.provider" => Text::SettingsProvider,
            "settings.provider_ph" => Text::SettingsProviderPh,
            "settings.provider_default_hint" => Text::SettingsProviderDefaultHint,
            "settings.save" => Text::SettingsSave,
            "settings.force_drivers" => Text::SettingsForceDrivers,
            "settings.force_drivers_hint" => Text::SettingsForceDriversHint,
            "console.title" => Text::ConsoleTitle,
            "console.clear" => Text::ConsoleClear,
            "console.open_logs" => Text::ConsoleOpenLogs,
            "console.log_file" => Text::ConsoleLogFile,
            "console.empty" => Text::ConsoleEmpty,
            "explore.title" => Text::ExploreTitle,
            "explore.search_ph" => Text::ExploreSearchPh,
            "explore.search" => Text::ExploreSearch,
            "explore.dest_none" => Text::ExploreDestNone,
            "explore.dest_line" => Text::ExploreDestLine,
            "explore.empty_results" => Text::ExploreEmptyResults,
            "explore.versions_title" => Text::ExploreVersionsTitle,
            "explore.versions_empty" => Text::ExploreVersionsEmpty,
            "explore.install" => Text::ExploreInstall,
            "explore.kind.mod" => Text::ExploreKindMod,
            "explore.kind.resourcepack" => Text::ExploreKindResourcepack,
            "explore.kind.shader" => Text::ExploreKindShader,
            "explore.kind.datapack" => Text::ExploreKindDatapack,
            "explore.kind.modpack" => Text::ExploreKindModpack,
            "explore.result_line" => Text::ExploreResultLine,
            "explore.page_prev" => Text::ExplorePagePrev,
            "explore.page_next" => Text::ExplorePageNext,
            "explore.page_info" => Text::ExplorePageInfo,
            "picker.version_title" => Text::PickerVersionTitle,
            "picker.search_ph" => Text::PickerSearchPh,
            "picker.cancel" => Text::PickerCancel,
            "picker.count" => Text::PickerCount,
            "picker.none" => Text::PickerNone,
            "picker.failed" => Text::PickerFailed,
            "loader_picker.title" => Text::LoaderPickerTitle,
            "loader_picker.search_ph" => Text::LoaderPickerSearchPh,
            "loader_picker.count" => Text::LoaderPickerCount,
            "loader_picker.loading" => Text::LoaderPickerLoading,
            "loader_picker.none" => Text::LoaderPickerNone,
            "content.title" => Text::ContentTitle,
            "content.refresh" => Text::ContentRefresh,
            "content.count" => Text::ContentCount,
            "content.empty" => Text::ContentEmpty,
            "content.toggle_on" => Text::ContentToggleOn,
            "content.toggle_off" => Text::ContentToggleOff,
            "content.update" => Text::ContentUpdate,
            "content.status_on" => Text::ContentStatusOn,
            "content.status_off" => Text::ContentStatusOff,
            "content.line" => Text::ContentLine,
            "content.outdated" => Text::ContentOutdated,
            "core.install.preparing" => Text::CoreInstallPreparing,
            "core.install.client_cache" => Text::CoreInstallClientCache,
            "core.install.client_cached" => Text::CoreInstallClientCached,
            "core.install.copy_to_instance" => Text::CoreInstallCopyToInstance,
            "core.progress.libraries" => Text::CoreProgressLibraries,
            "core.progress.assets" => Text::CoreProgressAssets,
            "core.install.assets_index" => Text::CoreInstallAssetsIndex,
            "core.natives" => Text::CoreNatives,
            "core.loader.download_library" => Text::CoreLoaderDownloadLibrary,
            "core.loader.download_file" => Text::CoreLoaderDownloadFile,
            "core.loader.processor" => Text::CoreLoaderProcessor,
            "core.content.installing" => Text::CoreContentInstalling,
            "core.modpack.downloading" => Text::CoreModpackDownloading,
            "core.modpack.file" => Text::CoreModpackFile,
            "core.error.required_field" => Text::CoreErrorRequiredField,
            "core.error.driver_load" => Text::CoreErrorDriverLoad,
            "core.error.driver_meta" => Text::CoreErrorDriverMeta,
            "core.error.driver_call" => Text::CoreErrorDriverCall,
            "core.error.username_length" => Text::CoreErrorUsernameLength,
            "core.error.username_chars" => Text::CoreErrorUsernameChars,
            "core.error.no_game_driver" => Text::CoreErrorNoGameDriver,
            "core.error.assets_template" => Text::CoreErrorAssetsTemplate,
            "core.error.natives_download" => Text::CoreErrorNativesDownload,
            "core.error.natives_sha1" => Text::CoreErrorNativesSha1,
            "core.error.open_zip" => Text::CoreErrorOpenZip,
            "core.error.zip_entry" => Text::CoreErrorZipEntry,
            "core.error.runtime_download" => Text::CoreErrorRuntimeDownload,
            "core.error.runtime_sha256" => Text::CoreErrorRuntimeSha256,
            "core.error.runtime_format" => Text::CoreErrorRuntimeFormat,
            "core.error.runtime_tar" => Text::CoreErrorRuntimeTar,
            "core.error.runtime_no_exe" => Text::CoreErrorRuntimeNoExe,
            "core.error.runtime_no_driver" => Text::CoreErrorRuntimeNoDriver,
            "core.error.runtime_none" => Text::CoreErrorRuntimeNone,
            "core.error.runtime_no_checksum" => Text::CoreErrorRuntimeNoChecksum,
            "core.error.manifest_open" => Text::CoreErrorManifestOpen,
            "core.error.manifest_missing" => Text::CoreErrorManifestMissing,
            "core.error.manifest_read" => Text::CoreErrorManifestRead,
            "core.error.manifest_no_main_class" => Text::CoreErrorManifestNoMainClass,
            "core.error.processor_jar" => Text::CoreErrorProcessorJar,
            "core.error.processor_run" => Text::CoreErrorProcessorRun,
            "core.error.processor_exit" => Text::CoreErrorProcessorExit,
            "core.error.launch_kill" => Text::CoreErrorLaunchKill,
            "core.error.launch_start" => Text::CoreErrorLaunchStart,
            "core.error.modpack_download" => Text::CoreErrorModpackDownload,
            "core.error.modpack_sha1" => Text::CoreErrorModpackSha1,
            "core.error.modpack_open" => Text::CoreErrorModpackOpen,
            "core.error.modpack_index_missing" => Text::CoreErrorModpackIndexMissing,
            "core.error.modpack_index_read" => Text::CoreErrorModpackIndexRead,
            "core.error.modpack_no_minecraft" => Text::CoreErrorModpackNoMinecraft,
            "core.error.modpack_no_download" => Text::CoreErrorModpackNoDownload,
            "core.error.modpack_entry" => Text::CoreErrorModpackEntry,
            "core.error.source_no_download" => Text::CoreErrorSourceNoDownload,
            "core.error.invalid_filename" => Text::CoreErrorInvalidFilename,
            "core.error.invalid_path" => Text::CoreErrorInvalidPath,
            "app.starting" => Text::AppStarting,
            "app.data_root" => Text::AppDataRoot,
            "app.user_active" => Text::AppUserActive,
            "app.no_user" => Text::AppNoUser,
            "app.instances_loaded" => Text::AppInstancesLoaded,
            "app.drivers_loaded" => Text::AppDriversLoaded,
            "log.repeated" => Text::LogRepeated,
            "common.vanilla" => Text::CommonVanilla,
            "home.java_default" => Text::HomeJavaDefault,
            "console.no_log" => Text::ConsoleNoLog,
            "explore.no_source" => Text::ExploreNoSource,
            "loader_picker.no_drivers" => Text::LoaderPickerNoDrivers,
            "settings.language" => Text::SettingsLanguage,
            "settings.language_hint" => Text::SettingsLanguageHint,
            "settings.no_languages" => Text::SettingsNoLanguages,
            "msg.user_activated" => Text::MsgUserActivated,
            "msg.save_failed" => Text::MsgSaveFailed,
            "msg.delete_user_failed" => Text::MsgDeleteUserFailed,
            "msg.user_deleted" => Text::MsgUserDeleted,
            "msg.user_invalid" => Text::MsgUserInvalid,
            "msg.user_exists" => Text::MsgUserExists,
            "msg.user_created_active" => Text::MsgUserCreatedActive,
            "msg.save_user_failed" => Text::MsgSaveUserFailed,
            "msg.invalid_number" => Text::MsgInvalidNumber,
            "msg.instance_required" => Text::MsgInstanceRequired,
            "msg.loader_invalid" => Text::MsgLoaderInvalid,
            "msg.select_instance" => Text::MsgSelectInstance,
            "msg.instance_saved" => Text::MsgInstanceSaved,
            "msg.instance_not_found" => Text::MsgInstanceNotFound,
            "msg.instance_deleted" => Text::MsgInstanceDeleted,
            "msg.delete_instance_failed" => Text::MsgDeleteInstanceFailed,
            "msg.game_running" => Text::MsgGameRunning,
            "msg.install_in_progress" => Text::MsgInstallInProgress,
            "msg.no_user_to_play" => Text::MsgNoUserToPlay,
            "app.play.installing_version" => Text::AppPlayInstallingVersion,
            "msg.install_version_failed" => Text::MsgInstallVersionFailed,
            "msg.version_installed" => Text::MsgVersionInstalled,
            "msg.install_natives_failed" => Text::MsgInstallNativesFailed,
            "msg.natives_installed" => Text::MsgNativesInstalled,
            "msg.java_searching" => Text::MsgJavaSearching,
            "msg.java_fallback" => Text::MsgJavaFallback,
            "msg.load_drivers_failed" => Text::MsgLoadDriversFailed,
            "msg.loader_driver_missing" => Text::MsgLoaderDriverMissing,
            "msg.loader_plan_loading" => Text::MsgLoaderPlanLoading,
            "msg.loader_installing" => Text::MsgLoaderInstalling,
            "msg.loader_install_failed" => Text::MsgLoaderInstallFailed,
            "msg.loader_plan_failed" => Text::MsgLoaderPlanFailed,
            "msg.game_exited" => Text::MsgGameExited,
            "msg.java_path" => Text::MsgJavaPath,
            "msg.launch_command" => Text::MsgLaunchCommand,
            "msg.playing" => Text::MsgPlaying,
            "msg.game_start_failed" => Text::MsgGameStartFailed,
            "msg.loading_versions_list" => Text::MsgLoadingVersionsList,
            "msg.no_game_driver" => Text::MsgNoGameDriver,
            "msg.versions_loaded" => Text::MsgVersionsLoaded,
            "msg.load_versions_failed" => Text::MsgLoadVersionsFailed,
            "msg.loading_loader_versions" => Text::MsgLoadingLoaderVersions,
            "msg.driver_not_found" => Text::MsgDriverNotFound,
            "msg.loader_versions_loaded" => Text::MsgLoaderVersionsLoaded,
            "msg.load_loader_versions_failed" => Text::MsgLoadLoaderVersionsFailed,
            "msg.search_in_progress" => Text::MsgSearchInProgress,
            "msg.searching" => Text::MsgSearching,
            "msg.source_not_found" => Text::MsgSourceNotFound,
            "msg.search_results" => Text::MsgSearchResults,
            "msg.search_failed" => Text::MsgSearchFailed,
            "msg.project_versions_loaded" => Text::MsgProjectVersionsLoaded,
            "msg.download_in_progress" => Text::MsgDownloadInProgress,
            "msg.version_not_found" => Text::MsgVersionNotFound,
            "msg.select_instance_instances" => Text::MsgSelectInstanceInstances,
            "msg.version_no_file" => Text::MsgVersionNoFile,
            "msg.modpack_no_user" => Text::MsgModpackNoUser,
            "msg.modpack_installed_instance" => Text::MsgModpackInstalledInstance,
            "msg.install_modpack_failed" => Text::MsgInstallModpackFailed,
            "msg.content_installed" => Text::MsgContentInstalled,
            "msg.install_content_failed" => Text::MsgInstallContentFailed,
            "msg.select_instance_for_content" => Text::MsgSelectInstanceForContent,
            "msg.content_loaded" => Text::MsgContentLoaded,
            "msg.load_content_failed" => Text::MsgLoadContentFailed,
            "msg.content_activated" => Text::MsgContentActivated,
            "msg.content_deactivated" => Text::MsgContentDeactivated,
            "msg.toggle_content_failed" => Text::MsgToggleContentFailed,
            "msg.content_deleted" => Text::MsgContentDeleted,
            "msg.delete_content_failed" => Text::MsgDeleteContentFailed,
            "msg.no_provenance" => Text::MsgNoProvenance,
            "msg.provenance_incomplete" => Text::MsgProvenanceIncomplete,
            "msg.source_missing" => Text::MsgSourceMissing,
            "msg.check_updates_failed" => Text::MsgCheckUpdatesFailed,
            "msg.already_latest" => Text::MsgAlreadyLatest,
            "msg.new_version_no_file" => Text::MsgNewVersionNoFile,
            "msg.install_update_failed" => Text::MsgInstallUpdateFailed,
            "msg.content_updated" => Text::MsgContentUpdated,
            "msg.version_chosen" => Text::MsgVersionChosen,
            "msg.loader_chosen" => Text::MsgLoaderChosen,
            "msg.create_user_first" => Text::MsgCreateUserFirst,
            "msg.instance_name_version_required" => Text::MsgInstanceNameVersionRequired,
            "msg.instance_created" => Text::MsgInstanceCreated,
            "msg.create_instance_failed" => Text::MsgCreateInstanceFailed,
            "msg.stopping_game" => Text::MsgStoppingGame,
            "msg.stop_failed" => Text::MsgStopFailed,
            "msg.settings_saved" => Text::MsgSettingsSaved,
            "msg.logs_folder" => Text::MsgLogsFolder,
            "msg.job_lost" => Text::MsgJobLost,
            "msg.drivers_recreated" => Text::MsgDriversRecreated,
            "msg.recreate_drivers_failed" => Text::MsgRecreateDriversFailed,
            "msg.checking_updates" => Text::MsgCheckingUpdates,
            "msg.uuid_regenerated" => Text::MsgUuidRegenerated,
            "msg.uuid_custom_set" => Text::MsgUuidCustomSet,
            "msg.invalid_uuid" => Text::MsgInvalidUuid,
            "msg.user_not_found" => Text::MsgUserNotFound,
            "about.title" => Text::AboutTitle,
            "about.version" => Text::AboutVersion,
            "about.note" => Text::AboutNote,
            "about.licenses" => Text::AboutLicenses,
            "language_picker.title" => Text::LanguagePickerTitle,
            "language_picker.search_ph" => Text::LanguagePickerSearchPh,
            "language_picker.count" => Text::LanguagePickerCount,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_e_aliases() {
        assert_eq!(Language::default(), Language::English);
        assert_eq!(Language::from_id(""), Language::English);
        assert_eq!(Language::from_id("en-US"), Language::English);
        assert_eq!(Language::from_id("pt-BR"), Language::PortugueseBrazil);
        for lang in Language::ALL {
            assert_eq!(Language::from_id(lang.id()), lang);
            assert!(!lang.display_name().is_empty());
        }
    }

    #[test]
    fn chave_vai_e_volta() {
        for text in [
            Text::StatusReady,
            Text::NavHome,
            Text::MsgSettingsSaved,
            Text::CoreErrorRequiredField,
            Text::CoreErrorModpackSha1,
            Text::MsgJobLost,
        ] {
            assert_eq!(Text::from_key(text.key()), Some(text));
        }
        assert_eq!(Text::from_key("nao-existe"), None);
    }

    #[test]
    fn err_default_resolve_do_json_embutido() {
        let err = err_default(Text::CoreErrorRequiredField, &[("key", "id".to_string())]);
        assert_eq!(err.to_string(), "Missing required field: id");
    }

    #[test]
    fn dictionary_converte_json_com_fallback() {
        let root = std::env::temp_dir().join(format!("fogueira-lang-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::with_root(&root);
        let dir = languages_dir(&paths);
        std::fs::create_dir_all(&dir).expect("cria languages/");
        std::fs::write(
            dir.join("english.json"),
            r#"{"nav.home":"Home","status.ready":"Ready."}"#,
        )
        .expect("escreve en");
        std::fs::write(
            dir.join("portuguese-brazil.json"),
            r#"{"nav.home":"Início"}"#,
        )
        .expect("escreve pt");

        let pt = dictionary(&paths, Language::PortugueseBrazil);
        assert_eq!(tr(Text::NavHome, &pt), "Início");
        // faltando no pt, cai para a base em inglês
        assert_eq!(tr(Text::StatusReady, &pt), "Ready.");
        // chave desconhecida no JSON é ignorada na conversão
        std::fs::write(dir.join("english.json"), r#"{"nav.home":"Home","x.y":"z"}"#)
            .expect("reescreve en");
        let en = dictionary(&paths, Language::English);
        assert_eq!(tr(Text::NavHome, &en), "Home");
        assert_eq!(tr_repl(Text::NavHome, &en, &[]), "Home");

        let _ = std::fs::remove_dir_all(&root);
    }
}
