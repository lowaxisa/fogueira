use super::App;
use fogueira_core::accounts::{Account, AccountStore};
use fogueira_core::instance::LoaderRef;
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
        let name = self
            .accounts
            .iter()
            .find(|account| account.id == id)
            .map(|account| account.username.clone())
            .unwrap_or_default();
        let mut store = AccountStore::load(&self.paths).unwrap_or_default();
        store.remove(id);
        if let Err(err) = store.save(&self.paths) {
            let message = self.tr_repl(Text::MsgDeleteUserFailed, &[("error", err.to_string())]);
            self.say(message);
            return;
        }
        let dir = self.paths.user_dir(&name);
        if dir.exists()
            && let Err(err) = std::fs::remove_dir_all(&dir)
        {
            let message = self.tr_repl(Text::MsgDeleteUserFailed, &[("error", err.to_string())]);
            self.log(message);
        }
        self.refresh_accounts();
        let message = self.tr_repl(Text::MsgUserDeleted, &[("name", name)]);
        self.say(message);
    }

    pub(crate) fn create_user(&mut self) {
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
                // Migração única: configurações pré-cadastro (legado na
                // raiz) viram as deste usuário e saem da raiz — nunca
                // vazam para as contas seguintes.
                let legacy = self.paths.settings_file_for(None);
                let own = self.paths.settings_file_for(Some(&account.username));
                if legacy.exists() && !own.exists() {
                    if let Some(parent) = own.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    if std::fs::copy(&legacy, &own).is_ok() {
                        let _ = std::fs::remove_file(&legacy);
                    }
                }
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
        let mut store = AccountStore::load(&self.paths).unwrap_or_default();
        match store.regenerate_uuid(id, kind) {
            Some(fresh) => {
                if let Err(err) = store.save(&self.paths) {
                    let message = self.tr_repl(Text::MsgSaveFailed, &[("error", err.to_string())]);
                    self.say(message);
                    return;
                }
                self.refresh_accounts();
                let message =
                    self.tr_repl(Text::MsgUuidRegenerated, &[("uuid", fresh.to_string())]);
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
                let message = self.tr_repl(Text::MsgUuidCustomSet, &[("uuid", uuid.to_string())]);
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
        let target_id = self.editing.or_else(|| {
            self.selected
                .and_then(|index| self.instances.get(index))
                .map(|instance| instance.id)
        });
        let Some(instance) =
            target_id.and_then(|id| self.instances.iter_mut().find(|item| item.id == id))
        else {
            let message = self.tr(Text::MsgSelectInstance);
            self.say(message);
            return;
        };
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
        let saved_id = instance.id;
        match instance.save(&self.paths) {
            Ok(()) => {
                let message = self.tr(Text::MsgInstanceSaved);
                self.say(message);
                self.reload_instances();
                self.selected = self.instances.iter().position(|item| item.id == saved_id);
                self.loaded_instance = None;
                self.sync_edit_fields();
            }
            Err(err) => {
                let message = self.tr_repl(Text::MsgSaveFailed, &[("error", err.to_string())]);
                self.say(message);
            }
        }
    }

    pub(crate) fn delete_instance(&mut self, id: Uuid) {
        let Some(instance) = self.instances.iter().find(|item| item.id == id).cloned() else {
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
                if self.editing == Some(id) {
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
