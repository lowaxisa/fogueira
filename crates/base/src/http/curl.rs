use std::sync::atomic::{AtomicU64, Ordering};

use super::{HttpClient, HttpRequest, HttpResponse};
use crate::languages::{Text, tr_default};

static SEQ: AtomicU64 = AtomicU64::new(0);

/// Diretório temporário das requisições: dentro da raiz de dados
/// (`<root>/cache/http-tmp`), nunca no temp do sistema — o launcher
/// portátil não deixa rastro fora da pasta `fogueira/`. Só cai para o
/// temp do SO se a raiz não puder ser resolvida (dev/teste headless).
fn http_tmp_dir() -> std::path::PathBuf {
    match crate::paths::Paths::resolve() {
        Ok(paths) => {
            let dir = paths.cache().join("http-tmp");
            let _ = std::fs::create_dir_all(&dir);
            dir
        }
        Err(_) => std::env::temp_dir(),
    }
}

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
        let dir = http_tmp_dir();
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
        let dir = http_tmp_dir();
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
                        Err(tr_default(
                            Text::CoreErrorCurlReadBody,
                            &[("error", e.to_string())],
                        ))
                    }
                }
            }
            Ok(response) => {
                cleanup();
                Err(tr_default(
                    Text::CoreErrorHttpDownloadStatus,
                    &[
                        ("status", response.status.to_string()),
                        ("url", req.url.clone()),
                    ],
                ))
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

        super::validate_url(&req.url)?;
        super::validate_headers(&req.headers)?;
        let has_agent = req
            .headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("user-agent"));

        let mut cmd = Command::new("curl");
        crate::util::hide_console_window(&mut cmd);
        cmd.arg("-sS").arg("-L");
        // Só http(s) no pedido e nos redirects (nunca file:// etc.), teto de
        // redirects; a URL vai depois de `--` para nunca virar opção.
        cmd.args(proto_flags()).arg("--max-redirs").arg("10");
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
            std::fs::write(input_path, body).map_err(|e| {
                tr_default(Text::CoreErrorCurlWriteInput, &[("error", e.to_string())])
            })?;
            cmd.arg("--data-binary")
                .arg(format!("@{}", input_path.display()));
        }
        cmd.arg("--").arg(&req.url);

        let output = cmd
            .output()
            .map_err(|e| tr_default(Text::CoreErrorCurlExec, &[("error", e.to_string())]))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let detail = stderr.trim();
            let code = output
                .status
                .code()
                .map(|code| code.to_string())
                .unwrap_or_else(|| "?".to_string());
            if detail.is_empty() {
                return Err(tr_default(
                    Text::CoreErrorCurlFailedNoDetail,
                    &[("code", code)],
                ));
            }
            return Err(tr_default(
                Text::CoreErrorCurlFailed,
                &[("code", code), ("detail", detail.to_string())],
            ));
        }

        let status = String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse::<u16>()
            .map_err(|_| tr_default(Text::CoreErrorCurlBadStatus, &[]))?;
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

/// Flags de protocolo do curl: só http(s), no pedido e nos redirects.
/// A sintaxe do curl é lista separada por **vírgula** com `=` de restrição
/// exata (`=http,https`); com `:` o curl sai com código 2
/// ("unrecognized protocol") em toda requisição — foi o erro crítico da
/// release 0.1.0, descoberto via driver `mojang` (primeiro tráfego de rede).
fn proto_flags() -> [&'static str; 4] {
    ["--proto", "=http,https", "--proto-redir", "=http,https"]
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

#[cfg(test)]
mod tests {
    use super::proto_flags;

    #[test]
    fn proto_flags_use_comma() {
        let flags = proto_flags();
        // Regressão da release 0.1.0: `=http:https` (dois-pontos) quebrava
        // toda requisição do CurlClient com código 2 no curl.
        assert!(flags.contains(&"=http,https"));
        assert!(!flags.iter().any(|flag| flag.contains("http:https")));
        assert_eq!(flags[0], "--proto");
        assert_eq!(flags[2], "--proto-redir");
    }
}
