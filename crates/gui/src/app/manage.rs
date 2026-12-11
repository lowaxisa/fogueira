use super::App;
use fogueira_core::accounts::{Account, AccountStore};
use fogueira_core::instance::{Instance, LoaderRef};
use fogueira_core::languages::Text;
use uuid::Uuid;

impl App {
    pub(crate) fn activate_user(&mut self, id: Uuid) {
        let mut store = AccountStore::load(&self.paths).unwrap_or_default();
        let Some(username) = store
            .accounts
            .iter()
            .find(|account| account.id == id)
            .map(|account| account.username.clone())
        else {
            let message = self.tr(Text::MsgUserNotFound);
            self.say(message);
            return;
        };
        store.active = Some(username);
        match store.save(&self.paths) {
            Ok(()) => {
                self.refresh_accounts();
                let message = self.tr(Text::MsgUserActivated);
                self.say(message);
            }
            Err(err) => {
                let message = self.tr_repl(Text::MsgSaveFailed, &[("error", err.to_string())]);
                self.say(message);
            }
        }
    }

    pub(crate) fn delete_user(&mut self, id: Uuid) {
        // Sem o nome em memória, aborta: `user_dir("")` seria `users/` e o
        // `remove_dir_all` apagaria todos os usuários.
        let Some(name) = self
            .accounts
            .iter()
            .find(|account| account.id == id)
            .map(|account| account.username.clone())
            .filter(|name| !name.is_empty())
        else {
            let message = self.tr(Text::MsgUserNotFound);
            self.say(message);
            return;
        };
        // Jogo/instalação deste usuário não pode sobreviver à remoção.
        if self.active_user.as_deref() == Some(name.as_str())
            && let Some(handle) = &mut self.handle
        {
            let _ = handle.kill();
            self.handle = None;
        }
        let mut store = AccountStore::load(&self.paths).unwrap_or_default();
        store.remove(id);
        if let Err(err) = store.save(&self.paths) {
            let message = self.tr_repl(Text::MsgDeleteUserFailed, &[("error", err.to_string())]);
            self.say(message);
            return;
        }
        let dir = self.paths.user_dir(&name);
        let dir_error = if dir.exists() {
            std::fs::remove_dir_all(&dir).err()
        } else {
            None
        };
        // Instâncias moram em <raiz>/instances/<nome>/ (não sob o usuário):
        // remove as do dono apagado pelo campo `owner` do instance.json.
        if dir_error.is_none()
            && let Ok(entries) = std::fs::read_dir(self.paths.instances())
        {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Some(instance) = Instance::load_dir(&path)
                    && instance.owner == name
                {
                    let _ = std::fs::remove_dir_all(&path);
                }
            }
        }
        self.refresh_accounts();
        if let Some(err) = dir_error {
            let message = self.tr_repl(Text::MsgDeleteUserFailed, &[("error", err.to_string())]);
            self.say(message);
            return;
        }
        let message = self.tr_repl(Text::MsgUserDeleted, &[("name", name)]);
        self.say(message);
    }

    pub(crate) fn create_user(&mut self) {
        // Nome de conta é ASCII válido por contrato; o texto traduzido é
        // só placeholder da UI e nunca vira fallback persistido.
        let name = self.player_name.trim();
        let name = if name.is_empty() { "Player" } else { name };
        let account = match Account::offline(name) {
            Ok(account) => account,
            Err(err) => {
                let message = self.tr_repl(Text::MsgUserInvalid, &[("error", err.to_string())]);
                self.say(message);
                return;
            }
        };
        let mut store = AccountStore::load(&self.paths).unwrap_or_default();
        // Nome é a chave da pasta: duplicado (sem distinguir caixa) é recusado.
        if store.username_taken(&account.username) {
            let message = self.tr_repl(Text::MsgUserExists, &[("name", name.to_string())]);
            self.say(message);
            return;
        }
        let username = account.username.clone();
        store.accounts.push(account.clone());
        store.active = Some(account.username.clone());
        match store.save(&self.paths) {
            Ok(()) => {
                // A regra de migração do legado mora no `boot.f`
                // (categoria root): rodar as rotinas de boot agora
                // aplica na hora, sem esperar o próximo boot.
                fogueira_core::drivers::run_routines_boot(&self.paths);
                self.refresh_accounts();
                let message = self.tr_repl(Text::MsgUserCreatedActive, &[("name", username)]);
                self.say(message);
            }
            Err(err) => {
                let message = self.tr_repl(Text::MsgSaveUserFailed, &[("error", err.to_string())]);
                self.say(message);
            }
        }
    }

    pub(crate) fn regenerate_uuid(
        &mut self,
        id: Uuid,
        kind: fogueira_core::accounts::PlayerUuidKind,
    ) {
        let kind_label = match kind {
            fogueira_core::accounts::PlayerUuidKind::V3 => "3".to_string(),
            fogueira_core::accounts::PlayerUuidKind::V4 => "4".to_string(),
            fogueira_core::accounts::PlayerUuidKind::Custom => self.tr(Text::AccountUuidCustom),
        };
        let mut store = AccountStore::load(&self.paths).unwrap_or_default();
        match store.regenerate_uuid(id, kind) {
            Some(_fresh) => {
                if let Err(err) = store.save(&self.paths) {
                    let message = self.tr_repl(Text::MsgSaveFailed, &[("error", err.to_string())]);
                    self.say(message);
                    return;
                }
                self.refresh_accounts();
                // O valor do UUID nunca vai para status/console/log: só o
                // tipo gerado ("UUID v4 gerado.").
                let message = self.tr_repl(Text::MsgUuidRegenerated, &[("kind", kind_label)]);
                self.say(message);
            }
            None => {
                let message = self.tr(Text::MsgUserNotFound);
                self.say(message);
            }
        }
    }

    pub(crate) fn set_custom_uuid(&mut self) {
        // Vale para o usuário em edição (subpágina); sem edição, o ativo.
        let Some(id) = self
            .editing_user
            .or_else(|| self.active_account().map(|account| account.id))
        else {
            return;
        };
        let Some(uuid) = fogueira_core::accounts::parse_player_uuid(&self.custom_uuid) else {
            let message = self.tr(Text::MsgInvalidUuid);
            self.say(message);
            return;
        };
        let mut store = AccountStore::load(&self.paths).unwrap_or_default();
        if !store.set_player_uuid(id, uuid) {
            let message = self.tr(Text::MsgUserNotFound);
            self.say(message);
            return;
        }
        match store.save(&self.paths) {
            Ok(()) => {
                self.custom_uuid.clear();
                self.refresh_accounts();
                // Sem o valor no status/console/log: só confirma a troca.
                let message = self.tr(Text::MsgUuidCustomSet);
                self.say(message);
            }
            Err(err) => {
                let message = self.tr_repl(Text::MsgSaveFailed, &[("error", err.to_string())]);
                self.say(message);
            }
        }
    }

    pub(crate) fn ensure_account(&mut self) -> Option<Account> {
        if let Some(account) = self.active_account() {
            return Some(account);
        }
        // Há conta mas nenhuma ativa: ativa a primeira em vez de criar outra.
        if let Some(first) = self.accounts.first().map(|account| account.id) {
            self.activate_user(first);
            return self.active_account();
        }
        self.create_user();
        self.active_account()
    }

    pub(crate) fn save_instance_config(&mut self) {
        let parse_opt = |text: &str| -> Result<Option<u32>, String> {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                trimmed.parse::<u32>().map(Some).map_err(|_| {
                    self.tr_repl(Text::MsgInvalidNumber, &[("value", trimmed.to_string())])
                })
            }
        };
        let edit_name = self.edit_name.trim().to_string();
        let edit_version = self.edit_version.trim().to_string();
        if edit_name.is_empty() || edit_version.is_empty() {
            let message = self.tr(Text::MsgInstanceRequired);
            self.say(message);
            return;
        }
        let loader = match LoaderRef::parse(&self.edit_loader) {
            Some(loader) => loader,
            None => {
                let message = self.tr_repl(
                    Text::MsgLoaderInvalid,
                    &[("loader", self.edit_loader.clone())],
                );
                self.say(message);
                return;
            }
        };
        let java_major = match parse_opt(&self.edit_java_major) {
            Ok(value) => value,
            Err(err) => {
                self.say(err);
                return;
            }
        };
        let target_id = self.editing.clone().or_else(|| {
            self.selected
                .and_then(|index| self.instances.get(index))
                .map(|instance| instance.folder_name())
        });
        // Nome repetido avisa já (sem sufixo embutido no nome/pasta).
        if let Some(target) = &target_id
            && self.instances.iter().any(|other| {
                other.folder_name() != *target
                    && other.folder_name() == Instance::folder_slug(&edit_name)
            })
        {
            let message = self.tr(Text::MsgInstanceNameTaken);
            self.say(message);
            return;
        }
        let Some(instance) = target_id.and_then(|folder| {
            self.instances
                .iter_mut()
                .find(|item| item.folder_name() == folder)
        }) else {
            let message = self.tr(Text::MsgSelectInstance);
            self.say(message);
            return;
        };
        let old_dir = instance.dir(&self.paths);
        let old_folder = instance.folder_name();
        instance.name = edit_name;
        instance.game_version = edit_version;
        instance.loader = loader;
        instance.java_major_override = java_major;
        let java_path = self.edit_java_path.trim().to_string();
        instance.java_path = if java_path.is_empty() {
            None
        } else {
            Some(java_path)
        };
        instance.java_args = self
            .edit_java_args
            .split_whitespace()
            .map(|arg| arg.to_string())
            .collect();
        // A pasta segue o nome (slug puro; conflito já avisado acima).
        let new_folder = Instance::folder_slug(&instance.name.clone());
        if new_folder != old_folder {
            if old_dir.exists() {
                let new_dir = self.paths.instances().join(&new_folder);
                if let Err(err) = std::fs::rename(&old_dir, &new_dir) {
                    let message = self.tr_repl(Text::MsgSaveFailed, &[("error", err.to_string())]);
                    self.say(message);
                    return;
                }
            }
            instance.folder = new_folder;
        }
        let saved_folder = instance.folder_name();
        if self.editing.is_some() {
            self.editing = Some(saved_folder.clone());
        }
        match instance.save(&self.paths) {
            Ok(()) => {
                let message = self.tr(Text::MsgInstanceSaved);
                self.say(message);
                self.reload_instances();
                self.selected = self
                    .instances
                    .iter()
                    .position(|item| item.folder_name() == saved_folder);
                self.loaded_instance = None;
                self.sync_edit_fields();
            }
            Err(err) => {
                let message = self.tr_repl(Text::MsgSaveFailed, &[("error", err.to_string())]);
                self.say(message);
            }
        }
    }

    pub(crate) fn delete_instance(&mut self, folder: &str) {
        let Some(instance) = self
            .instances
            .iter()
            .find(|item| item.folder_name() == folder)
            .cloned()
        else {
            let message = self.tr(Text::MsgInstanceNotFound);
            self.say(message);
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
                if self.editing.as_deref() == Some(folder) {
                    self.editing = None;
                }
                let message =
                    self.tr_repl(Text::MsgInstanceDeleted, &[("name", instance.name.clone())]);
                self.say(message);
                self.reload_instances();
            }
            Err(err) => {
                let message =
                    self.tr_repl(Text::MsgDeleteInstanceFailed, &[("error", err.to_string())]);
                self.say(message);
            }
        }
    }
}
