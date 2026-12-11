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

use crate::languages::{Text, tr_default};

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

/// Valida a URL antes de qualquer transporte: só `http`/`https` absolutos,
/// sem espaços/controles e nunca começando com `-` (não pode virar opção
/// de linha de comando, ex.: no `curl`). Hosts privados/LAN não são
/// bloqueados aqui — drivers e URLs de planos são dados dos endpoints
/// oficiais/fontes configuradas pelo usuário.
pub(crate) fn validate_url(url: &str) -> std::result::Result<(), String> {
    let url = url.trim();
    if url.is_empty() || url.starts_with('-') {
        return Err(tr_default(Text::CoreErrorHttpInvalidUrl, &[]));
    }
    if url.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
        return Err(tr_default(
            Text::CoreErrorHttpInvalidUrlValue,
            &[("url", url.to_string())],
        ));
    }
    let Some((scheme, rest)) = url.split_once("://") else {
        return Err(tr_default(
            Text::CoreErrorHttpUrlNoScheme,
            &[("url", url.to_string())],
        ));
    };
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return Err(tr_default(
            Text::CoreErrorHttpUrlScheme,
            &[("scheme", scheme.to_string()), ("url", url.to_string())],
        ));
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    let host = host.strip_prefix('[').unwrap_or(host);
    let host = host.split(']').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    if host.is_empty() {
        return Err(tr_default(
            Text::CoreErrorHttpUrlNoHost,
            &[("url", url.to_string())],
        ));
    }
    Ok(())
}

/// Rejeita cabeçalhos com CRLF ou nome inválido (injeção de cabeçalho/opção).
pub(crate) fn validate_headers(headers: &[(String, String)]) -> std::result::Result<(), String> {
    for (key, value) in headers {
        if key.is_empty()
            || key.contains([':', '\r', '\n', ' '])
            || key.chars().any(|ch| ch.is_control())
            || value.contains(['\r', '\n'])
        {
            return Err(tr_default(
                Text::CoreErrorHttpInvalidHeader,
                &[("key", key.to_string())],
            ));
        }
    }
    Ok(())
}

pub fn get_text(http: &dyn HttpClient, url: &str) -> std::result::Result<String, String> {
    validate_url(url)?;
    let req = HttpRequest {
        method: "GET".to_string(),
        url: url.to_string(),
        headers: Vec::new(),
        body: None,
    };
    let resp = http.request(req)?;
    if resp.status != 200 {
        return Err(tr_default(
            Text::CoreErrorHttpStatus,
            &[
                ("status", resp.status.to_string()),
                ("url", url.to_string()),
            ],
        ));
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
    let mut file = std::fs::File::open(path).map_err(|e| {
        tr_default(
            Text::CoreErrorOpenFile,
            &[
                ("path", path.display().to_string()),
                ("error", e.to_string()),
            ],
        )
    })?;
    let mut hasher = Sha1::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| {
            tr_default(
                Text::CoreErrorReadFile,
                &[
                    ("path", path.display().to_string()),
                    ("error", e.to_string()),
                ],
            )
        })?;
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
    validate_url(url)?;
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
            return Err(tr_default(
                Text::CoreErrorShaMismatch,
                &[
                    ("url", url.to_string()),
                    ("expected", expected.to_string()),
                    ("actual", actual),
                ],
            ));
        }
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            tr_default(
                Text::CoreErrorCreateDir,
                &[
                    ("path", parent.display().to_string()),
                    ("error", e.to_string()),
                ],
            )
        })?;
    }
    std::fs::write(dest, &bytes).map_err(|e| {
        tr_default(
            Text::CoreErrorWriteFile,
            &[
                ("path", dest.display().to_string()),
                ("error", e.to_string()),
            ],
        )
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{validate_headers, validate_url};

    #[test]
    fn url_http_and_https_only() {
        assert!(validate_url("https://example.com/x.jar").is_ok());
        assert!(validate_url("http://example.com/x.jar").is_ok());
        assert!(validate_url("file:///etc/passwd").is_err());
        assert!(validate_url("-o/tmp/x").is_err());
        assert!(validate_url("--config=/tmp/x").is_err());
        assert!(validate_url("https://").is_err());
        assert!(validate_url("https://exa mple.com/x").is_err());
        assert!(validate_url("example.com/x").is_err());
    }

    #[test]
    fn header_without_crlf() {
        assert!(validate_headers(&[("X-Test".into(), "ok".into())]).is_ok());
        assert!(validate_headers(&[("X-Test".into(), "a\r\nInjected: 1".into())]).is_err());
        assert!(validate_headers(&[("X-Test: 1".into(), "ok".into())]).is_err());
        assert!(validate_headers(&[]).is_ok());
    }
}
