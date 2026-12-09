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
use std::sync::atomic::{AtomicU64, Ordering};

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

static SEQ: AtomicU64 = AtomicU64::new(0);

/// Transporte baseado no `curl` do sistema.
///
/// Não puxa dependências com build script (útil sob Smart App Control, que
/// bloqueia a execução de binários recém-compilados como os build scripts do
/// Cargo). Para produção de longa duração, prefira a feature `reqwest`.
#[derive(Default)]
pub struct CurlClient;

impl CurlClient {
    /// Cria o transporte.
    pub fn new() -> Self {
        Self
    }
}

impl HttpClient for CurlClient {
    fn request(&self, req: HttpRequest) -> std::result::Result<HttpResponse, String> {
        let id = format!(
            "fogueira-http-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        );
        let dir = std::env::temp_dir();
        let headers_path = dir.join(format!("{id}.headers"));
        let body_path = dir.join(format!("{id}.body"));
        let input_path = dir.join(format!("{id}.in"));

        let result = self.run(&req, &headers_path, &body_path, &input_path, false);
        let _ = std::fs::remove_file(&headers_path);
        let _ = std::fs::remove_file(&body_path);
        let _ = std::fs::remove_file(&input_path);
        result
    }

    fn download(&self, req: HttpRequest) -> std::result::Result<Vec<u8>, String> {
        let id = format!(
            "fogueira-http-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        );
        let dir = std::env::temp_dir();
        let headers_path = dir.join(format!("{id}.headers"));
        let body_path = dir.join(format!("{id}.body"));
        let input_path = dir.join(format!("{id}.in"));

        let result = self.run(&req, &headers_path, &body_path, &input_path, true);
        let cleanup = || {
            let _ = std::fs::remove_file(&headers_path);
            let _ = std::fs::remove_file(&body_path);
            let _ = std::fs::remove_file(&input_path);
        };
        match result {
            Ok(response) if (200..300).contains(&response.status) => {
                match std::fs::read(&body_path) {
                    Ok(bytes) => {
                        cleanup();
                        Ok(bytes)
                    }
                    Err(e) => {
                        cleanup();
                        Err(format!("ler corpo do download: {e}"))
                    }
                }
            }
            Ok(response) => {
                cleanup();
                Err(format!("HTTP {} ao baixar {}", response.status, req.url))
            }
            Err(e) => {
                cleanup();
                Err(e)
            }
        }
    }
}

impl CurlClient {
    fn run(
        &self,
        req: &HttpRequest,
        headers_path: &std::path::Path,
        body_path: &std::path::Path,
        input_path: &std::path::Path,
        download: bool,
    ) -> std::result::Result<HttpResponse, String> {
        use std::process::Command;

        let has_agent = req
            .headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("user-agent"));

        let mut cmd = Command::new("curl");
        cmd.arg("-sS").arg("-L");
        if download {
            // Arquivos grandes: sem teto curto, mas aborta se travar/lento.
            cmd.arg("--connect-timeout")
                .arg("10")
                .arg("--speed-limit")
                .arg("2048")
                .arg("--speed-time")
                .arg("20")
                .arg("--max-time")
                .arg("300");
        } else {
            cmd.arg("--max-time").arg("20");
        }
        cmd.arg("-X")
            .arg(&req.method)
            .arg("--dump-header")
            .arg(headers_path)
            .arg("--output")
            .arg(body_path)
            .arg("--write-out")
            .arg("%{http_code}");
        if !has_agent {
            cmd.arg("-A")
                .arg(concat!("fogueira/", env!("CARGO_PKG_VERSION")));
        }
        for (key, value) in &req.headers {
            cmd.arg("-H").arg(format!("{key}: {value}"));
        }
        if let Some(body) = &req.body {
            std::fs::write(input_path, body).map_err(|e| format!("curl: {e}"))?;
            cmd.arg("--data-binary")
                .arg(format!("@{}", input_path.display()));
        }
        cmd.arg(&req.url);

        let output = cmd
            .output()
            .map_err(|e| format!("não foi possível executar 'curl': {e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let detail = stderr.trim();
            let code = output
                .status
                .code()
                .map(|code| code.to_string())
                .unwrap_or_else(|| "?".to_string());
            if detail.is_empty() {
                return Err(format!("curl falhou (código {code}, sem detalhes)"));
            }
            return Err(format!("curl falhou (código {code}): {detail}"));
        }

        let status = String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse::<u16>()
            .map_err(|_| "curl: status HTTP inválido".to_string())?;
        let headers = std::fs::read_to_string(headers_path)
            .map(|text| parse_headers(&text))
            .unwrap_or_default();
        let body = std::fs::read(body_path)
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .unwrap_or_default();
        Ok(HttpResponse {
            status,
            headers,
            body,
        })
    }
}

fn parse_headers(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        if line.starts_with("HTTP/") {
            out.clear();
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            out.push((key.trim().to_string(), value.trim().to_string()));
        }
    }
    out
}

/// Implementação real baseada em `reqwest` (bloqueante).
#[cfg(feature = "reqwest")]
pub struct ReqwestClient {
    client: reqwest::blocking::Client,
}

#[cfg(feature = "reqwest")]
impl ReqwestClient {
    /// Cria o cliente com um `User-Agent` próprio do Fogueira.
    pub fn new() -> Self {
        let client = reqwest::blocking::Client::builder()
            .user_agent(concat!("fogueira/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(std::time::Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::blocking::Client::new());
        Self { client }
    }
}

#[cfg(feature = "reqwest")]
impl Default for ReqwestClient {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "reqwest")]
impl HttpClient for ReqwestClient {
    fn request(&self, req: HttpRequest) -> std::result::Result<HttpResponse, String> {
        let method = reqwest::Method::from_bytes(req.method.as_bytes())
            .map_err(|e| format!("método HTTP inválido '{}': {e}", req.method))?;
        let mut builder = self.client.request(method, &req.url);
        for (k, v) in &req.headers {
            builder = builder.header(k, v);
        }
        if let Some(body) = req.body {
            builder = builder.body(body);
        }
        builder = builder.timeout(std::time::Duration::from_secs(20));
        let resp = builder.send().map_err(|e| e.to_string())?;
        let status = resp.status().as_u16();
        let headers = resp
            .headers()
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or_default().to_string()))
            .collect();
        let body = resp.text().map_err(|e| e.to_string())?;
        Ok(HttpResponse {
            status,
            headers,
            body,
        })
    }

    fn download(&self, req: HttpRequest) -> std::result::Result<Vec<u8>, String> {
        let method = reqwest::Method::from_bytes(req.method.as_bytes())
            .map_err(|e| format!("método HTTP inválido '{}': {e}", req.method))?;
        let mut builder = self.client.request(method, &req.url);
        for (k, v) in &req.headers {
            builder = builder.header(k, v);
        }
        let resp = builder.send().map_err(|e| e.to_string())?;
        let bytes = resp.bytes().map_err(|e| e.to_string())?;
        Ok(bytes.to_vec())
    }
}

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
