//! Cliente HTTP mínimo usado pelos drivers da sub-linguagem Fogo.
//!
//! A linguagem nunca fala com a rede diretamente: toda requisição passa por um
//! [`HttpClient`] injetado. Isso mantém os drivers testáveis com um transporte
//! falso e centraliza o `User-Agent`/política de rede no Rust.
//!
//! O transporte padrão invoca o `curl` do sistema (sem dependências extras,
//! funciona sob políticas de aplicativo restritivas). A implementação com
//! `reqwest` fica disponível atrás da feature `reqwest`.

use std::path::Path;
use std::rc::Rc;

use sha1::{Digest, Sha1};
use sha2::Sha256;

/// Requisição HTTP independente de transporte.
#[derive(Debug, Clone)]
pub struct HttpRequest {
    /// Método (`GET`, `POST`, ...).
    pub method: String,
    /// URL absoluta.
    pub url: String,
    /// Cabeçalhos a enviar.
    pub headers: Vec<(String, String)>,
    /// Corpo opcional.
    pub body: Option<String>,
}

/// Resposta HTTP independente de transporte.
#[derive(Debug, Clone)]
pub struct HttpResponse {
    /// Código de status.
    pub status: u16,
    /// Cabeçalhos recebidos.
    pub headers: Vec<(String, String)>,
    /// Corpo em texto UTF-8 (perda controlada).
    pub body: String,
}

/// Transporte HTTP injetável.
pub trait HttpClient: Send + Sync {
    /// Executa uma requisição e devolve a resposta, ou uma mensagem de erro.
    fn request(&self, req: HttpRequest) -> std::result::Result<HttpResponse, String>;

    /// Baixa o corpo da resposta como bytes (para downloads binários).
    fn download(&self, req: HttpRequest) -> std::result::Result<Vec<u8>, String>;
}

/// Cria o transporte padrão do sistema.
pub fn default_client() -> Rc<dyn HttpClient> {
    Rc::new(CurlClient::new())
}

mod curl;
#[cfg(feature = "reqwest")]
mod reqwest;

pub use curl::CurlClient;
#[cfg(feature = "reqwest")]
pub use reqwest::ReqwestClient;

pub fn get_text(http: &dyn HttpClient, url: &str) -> std::result::Result<String, String> {
    let req = HttpRequest {
        method: "GET".to_string(),
        url: url.to_string(),
        headers: Vec::new(),
        body: None,
    };
    let resp = http.request(req)?;
    if resp.status != 200 {
        return Err(format!("HTTP {} em {url}", resp.status));
    }
    Ok(resp.body)
}

pub fn sha1_hex(data: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(data);
    let digest = hasher.finalize();
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let digest = hasher.finalize();
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn sha1_file(path: &Path) -> std::result::Result<String, String> {
    use std::io::Read;
    let mut file =
        std::fs::File::open(path).map_err(|e| format!("abrir {}: {e}", path.display()))?;
    let mut hasher = Sha1::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("ler {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub fn download_file(
    http: &dyn HttpClient,
    url: &str,
    dest: &Path,
    expected_sha1: Option<&str>,
) -> std::result::Result<(), String> {
    let req = HttpRequest {
        method: "GET".to_string(),
        url: url.to_string(),
        headers: Vec::new(),
        body: None,
    };
    let mut bytes = None;
    let mut last_err = String::new();
    for _ in 0..2 {
        match http.download(req.clone()) {
            Ok(data) => {
                bytes = Some(data);
                break;
            }
            Err(err) => last_err = err,
        }
    }
    let bytes = bytes.ok_or(last_err)?;
    if let Some(expected) = expected_sha1 {
        let actual = sha1_hex(&bytes);
        if actual != expected {
            return Err(format!(
                "SHA-1 divergente em {url}: esperado {expected}, obtido {actual}"
            ));
        }
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("criar {}: {e}", parent.display()))?;
    }
    std::fs::write(dest, &bytes).map_err(|e| format!("escrever {}: {e}", dest.display()))?;
    Ok(())
}
