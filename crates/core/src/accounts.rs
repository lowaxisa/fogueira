//! Contas de jogador. No Fogueira o foco são contas **offline**.
//!
//! Uma conta offline deriva seu UUID de forma determinística a partir do nome,
//! usando o mesmo esquema do Minecraft (`OfflinePlayer:<nome>` com MD5). Assim
//! o jogador mantém a mesma identidade em todas as sessões.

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

/// Uma conta de jogador.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    /// Identificador interno da conta (estável).
    pub id: Uuid,
    /// Nome de exibição/in-game (3 a 16 caracteres).
    pub username: String,
    /// Tipo da conta.
    #[serde(default)]
    pub kind: AccountKind,
}

impl Account {
    /// Cria uma conta offline, validando o nome e derivando o UUID.
    pub fn offline(username: impl Into<String>) -> Result<Self> {
        let username = username.into();
        validate_username(&username)?;
        Ok(Self {
            id: offline_uuid(&username),
            username,
            kind: AccountKind::Offline,
        })
    }

    /// UUID no formato exigido pelo cliente (com hífens).
    pub fn uuid(&self) -> String {
        self.id.to_string()
    }

    /// Variante sem hífens, usada em alguns lugares do protocolo.
    pub fn uuid_simple(&self) -> String {
        self.id.simple().to_string()
    }
}

/// Deriva o UUID offline do Minecraft para um nome.
///
/// Equivale a `UUID.nameUUIDFromBytes("OfflinePlayer:<nome>")` no Java:
/// MD5 de `"OfflinePlayer:<nome>"`, com os bits de versão (3) e variante (RFC
/// 4122) ajustados.
pub fn offline_uuid(username: &str) -> Uuid {
    let mut hasher = Md5::new();
    hasher.update(format!("OfflinePlayer:{username}").as_bytes());
    let mut bytes: [u8; 16] = hasher.finalize().into();
    bytes[6] = (bytes[6] & 0x0f) | 0x30; // versão 3
    bytes[8] = (bytes[8] & 0x3f) | 0x80; // variante RFC 4122
    Uuid::from_bytes(bytes)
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
    /// Conta selecionada para jogar.
    #[serde(default)]
    pub active: Option<Uuid>,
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

    /// Adiciona uma conta e a torna ativa se ainda não houver uma.
    pub fn add(&mut self, account: Account) {
        if self.active.is_none() {
            self.active = Some(account.id);
        }
        self.accounts.push(account);
    }

    /// Remove uma conta pelo id, ajustando a conta ativa se necessário.
    pub fn remove(&mut self, id: Uuid) {
        self.accounts.retain(|a| a.id != id);
        if self.active == Some(id) {
            self.active = self.accounts.first().map(|a| a.id);
        }
    }

    /// Conta atualmente selecionada.
    pub fn active_account(&self) -> Option<&Account> {
        let id = self.active?;
        self.accounts.iter().find(|a| a.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_offline_e_deterministico() {
        let a = offline_uuid("Notch");
        let b = offline_uuid("Notch");
        assert_eq!(a, b);
        // UUID offline conhecido do Notch.
        assert_eq!(a.to_string(), "b50ad385-829d-3141-a216-7e7d7539ba7f");
    }

    #[test]
    fn valida_nome_de_usuario() {
        assert!(Account::offline("Player_1").is_ok());
        assert!(Account::offline("ab").is_err());
        assert!(Account::offline("nome com espaço").is_err());
    }
}
