//! Contas de jogador. No Fogueira o foco são contas **offline**.
//!
//! A pasta do usuário usa o **nome literal** da conta (`users/<username>/`
//! — settings e instâncias); o UUID serve para o jogo/autenticação (ex.:
//! servidores offline que usam o UUID como identidade).
//!
//! - `id`: identificador interno legado (só para casar/migrar contas e
//!   pastas antigas no formato anterior); não é mais chave de pasta;
//! - `player_uuid`: o UUID apresentado ao jogo no launch (`--uuid`).
//!   **Padrão v4** (aleatório, gerado na criação); pode ser regenerado
//!   como v3 (determinístico do username, o clássico offline) ou v4, ou
//!   substituído por um personalizado — o usuário guarda o valor na
//!   edição da conta (`uuid_kind` registra como ele foi gerado).

use std::fs;

use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{FogueiraError, Result};
use crate::paths::Paths;

/// Tipo de conta. Por enquanto apenas offline; autenticação online (Microsoft)
/// pode ser adicionada como variante no futuro.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountKind {
    /// Conta offline (sem autenticação).
    #[default]
    Offline,
}

/// Como o UUID de jogador atual foi gerado (exibido na edição da conta).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerUuidKind {
    /// Determinístico do username (clássico offline `OfflinePlayer:<nome>`).
    V3,
    /// Aleatório (padrão na criação e na regeneração).
    #[default]
    V4,
    /// Definido manualmente pelo usuário.
    Custom,
}

/// Uma conta de jogador.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    /// Identificador interno da conta (chave de busca na GUI).
    #[serde(default = "Uuid::new_v4")]
    pub id: Uuid,
    /// UUID apresentado ao jogo. `None` em contas antigas = o próprio `id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_uuid: Option<Uuid>,
    /// Como `player_uuid` foi gerado.
    #[serde(default)]
    pub uuid_kind: PlayerUuidKind,
    /// Nome de exibição/in-game (3 a 16 caracteres) — também é a pasta
    /// `users/<username>/` (nome literal, único entre as contas).
    pub username: String,
    /// Tipo da conta.
    #[serde(default)]
    pub kind: AccountKind,
}

impl Account {
    /// Cria uma conta offline: UUID de jogador aleatório (v4, o padrão).
    pub fn offline(username: impl Into<String>) -> Result<Self> {
        let username = username.into();
        validate_username(&username)?;
        Ok(Self {
            id: Uuid::new_v4(),
            player_uuid: Some(Uuid::new_v4()),
            uuid_kind: PlayerUuidKind::V4,
            username,
            kind: AccountKind::Offline,
        })
    }

    /// UUID de jogador efetivo (o de jogo; cai para o id em contas antigas).
    pub fn player_id(&self) -> Uuid {
        self.player_uuid.unwrap_or(self.id)
    }

    /// UUID no formato exigido pelo cliente (com hífens).
    pub fn uuid(&self) -> String {
        self.player_id().to_string()
    }

    /// Variante sem hífens, usada em alguns lugares do protocolo.
    pub fn uuid_simple(&self) -> String {
        self.player_id().simple().to_string()
    }

    /// Regenera o UUID de jogador no padrão pedido: **v3** = determinístico
    /// do username (clássico offline); **v4** = aleatório novo.
    pub fn regenerate(&mut self, kind: PlayerUuidKind) -> Uuid {
        let fresh = match kind {
            PlayerUuidKind::V3 => offline_uuid(&self.username),
            _ => Uuid::new_v4(),
        };
        self.player_uuid = Some(fresh);
        self.uuid_kind = kind;
        fresh
    }

    /// Define um UUID de jogador personalizado.
    pub fn set_player_uuid(&mut self, uuid: Uuid) {
        self.player_uuid = Some(uuid);
        self.uuid_kind = PlayerUuidKind::Custom;
    }
}

/// UUID v3 clássico offline: `UUID.nameUUIDFromBytes("OfflinePlayer:<nome>")`
/// (MD5 com bits de versão 3 e variante RFC 4122) — o mesmo que servidores
/// offline usam para reconhecer o jogador pelo username.
pub fn offline_uuid(username: &str) -> Uuid {
    let mut hasher = Md5::new();
    hasher.update(format!("OfflinePlayer:{username}").as_bytes());
    let mut bytes: [u8; 16] = hasher.finalize().into();
    bytes[6] = (bytes[6] & 0x0f) | 0x30; // versão 3
    bytes[8] = (bytes[8] & 0x3f) | 0x80; // variante RFC 4122
    Uuid::from_bytes(bytes)
}

/// Interpreta texto como UUID (com ou sem hífens). `None` = inválido.
pub fn parse_player_uuid(text: &str) -> Option<Uuid> {
    Uuid::parse_str(text.trim()).ok()
}

fn validate_username(username: &str) -> Result<()> {
    if !(3..=16).contains(&username.chars().count()) {
        return Err(crate::languages::err_default(
            crate::languages::Text::CoreErrorUsernameLength,
            &[],
        ));
    }
    if !username
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(crate::languages::err_default(
            crate::languages::Text::CoreErrorUsernameChars,
            &[],
        ));
    }
    Ok(())
}

/// Conjunto de contas persistido em `accounts.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccountStore {
    /// Contas cadastradas.
    #[serde(default)]
    pub accounts: Vec<Account>,
    /// Conta selecionada para jogar — pelo **nome literal**.
    #[serde(default)]
    pub active: Option<String>,
}

impl AccountStore {
    /// Carrega o conjunto, retornando vazio se o arquivo não existir.
    pub fn load(paths: &Paths) -> Result<Self> {
        let path = paths.accounts_file();
        if !path.exists() {
            return Ok(Self::default());
        }
        let data = fs::read_to_string(&path).map_err(|e| FogueiraError::io(&path, e))?;
        Ok(serde_json::from_str(&data)?)
    }

    /// Grava o conjunto em disco.
    pub fn save(&self, paths: &Paths) -> Result<()> {
        paths.ensure_root()?;
        let path = paths.accounts_file();
        let data = serde_json::to_string_pretty(self)?;
        fs::write(&path, data).map_err(|e| FogueiraError::io(&path, e))
    }

    /// Já existe conta com este nome (sem distinguir caixa)? O nome é a
    /// chave das pastas `users/<username>/`, então não pode repetir.
    pub fn username_taken(&self, username: &str) -> bool {
        self.accounts
            .iter()
            .any(|a| a.username.eq_ignore_ascii_case(username))
    }

    /// Adiciona uma conta e a torna ativa se ainda não houver uma.
    /// Recusa nome duplicado (a pasta é por nome literal). `false` = recusou.
    pub fn add(&mut self, account: Account) -> bool {
        if self.username_taken(&account.username) {
            return false;
        }
        if self.active.is_none() {
            self.active = Some(account.username.clone());
        }
        self.accounts.push(account);
        true
    }

    /// Remove uma conta pelo id, ajustando a conta ativa se necessário.
    pub fn remove(&mut self, id: Uuid) {
        let removed_name = self
            .accounts
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.username.clone());
        self.accounts.retain(|a| a.id != id);
        if removed_name.is_some() && self.active == removed_name {
            self.active = self.accounts.first().map(|a| a.username.clone());
        }
    }

    /// Conta atualmente selecionada.
    pub fn active_account(&self) -> Option<&Account> {
        let name = self.active.as_ref()?;
        self.accounts.iter().find(|a| a.username == *name)
    }

    /// Regenera o UUID de jogador da conta no padrão pedido (v3/v4).
    pub fn regenerate_uuid(&mut self, id: Uuid, kind: PlayerUuidKind) -> Option<Uuid> {
        let account = self.accounts.iter_mut().find(|a| a.id == id)?;
        Some(account.regenerate(kind))
    }

    /// Define um UUID de jogador personalizado. `false` = conta não existe.
    pub fn set_player_uuid(&mut self, id: Uuid, uuid: Uuid) -> bool {
        match self.accounts.iter_mut().find(|a| a.id == id) {
            Some(account) => {
                account.set_player_uuid(uuid);
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_de_jogador_e_aleatorio_por_conta() {
        let a = Account::offline("JogadorUm").expect("conta a");
        let b = Account::offline("JogadorUm").expect("conta b");
        // Aleatório por conta: mesmo nome, ids e UUIDs diferentes.
        assert_ne!(a.id, b.id);
        assert_ne!(a.player_id(), b.player_id());
        assert_eq!(a.uuid(), a.player_id().to_string());
    }

    #[test]
    fn regenerar_v3_v4_e_personalizar() {
        let mut account = Account::offline("JogadorUm").expect("conta");
        assert_eq!(account.uuid_kind, PlayerUuidKind::V4, "padrão é v4");

        let v4 = account.regenerate(PlayerUuidKind::V4);
        assert_eq!(account.uuid_kind, PlayerUuidKind::V4);
        assert_eq!(account.player_id(), v4);
        assert_eq!(v4.get_version_num(), 4);

        let v3 = account.regenerate(PlayerUuidKind::V3);
        assert_eq!(v3.get_version_num(), 3);
        assert_eq!(account.uuid_kind, PlayerUuidKind::V3);
        assert_eq!(v3, offline_uuid("JogadorUm"), "v3 é determinístico do nome");

        let custom = Uuid::parse_str("123e4567-e89b-12d3-a456-426614174000").expect("uuid fixo");
        account.set_player_uuid(custom);
        assert_eq!(account.player_id(), custom);
        assert_eq!(account.uuid_kind, PlayerUuidKind::Custom);
    }

    #[test]
    fn nome_duplicado_eh_recusado() {
        let mut store = AccountStore::default();
        assert!(store.add(Account::offline("Alice").expect("alice")));
        assert!(store.username_taken("alice"), "caixa não distingue");
        assert!(!store.add(Account::offline("ALICE").expect("alice 2")));
        assert_eq!(store.accounts.len(), 1);
        assert_eq!(store.active.as_deref(), Some("Alice"));
    }

    #[test]
    fn parse_uuid_aceita_com_e_sem_hifens() {
        let with = parse_player_uuid("123e4567-e89b-12d3-a456-426614174000").expect("com hífens");
        let without = parse_player_uuid("123e4567e89b12d3a456426614174000").expect("sem hífens");
        assert_eq!(with, without);
        assert!(parse_player_uuid("não-é-uuid").is_none());
        assert!(parse_player_uuid("").is_none());
    }

    #[test]
    fn valida_nome_de_usuario() {
        assert!(Account::offline("Player_1").is_ok());
        assert!(Account::offline("ab").is_err());
        assert!(Account::offline("nome com espaço").is_err());
    }
}
