use super::{HttpClient, HttpRequest, HttpResponse};
use crate::languages::{Text, tr_default};

/// Implementação real baseada em `reqwest` (bloqueante).
pub struct ReqwestClient {
    client: reqwest::blocking::Client,
}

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

impl Default for ReqwestClient {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpClient for ReqwestClient {
    fn request(&self, req: HttpRequest) -> std::result::Result<HttpResponse, String> {
        super::validate_url(&req.url)?;
        super::validate_headers(&req.headers)?;
        let method = reqwest::Method::from_bytes(req.method.as_bytes()).map_err(|e| {
            tr_default(
                Text::CoreErrorHttpBadMethod,
                &[("method", req.method.clone()), ("error", e.to_string())],
            )
        })?;
        let mut builder = self.client.request(method, &req.url);
        for (k, v) in &req.headers {
            builder = builder.header(k, v);
        }
        if let Some(body) = req.body {
            builder = builder.body(body);
        }
        builder = builder.timeout(std::time::Duration::from_secs(20));
        let resp = builder
            .send()
            .map_err(|e| tr_default(Text::CoreErrorReqwestSend, &[("error", e.to_string())]))?;
        let status = resp.status().as_u16();
        let headers = resp
            .headers()
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or_default().to_string()))
            .collect();
        let body = resp
            .text()
            .map_err(|e| tr_default(Text::CoreErrorReqwestReadBody, &[("error", e.to_string())]))?;
        Ok(HttpResponse {
            status,
            headers,
            body,
        })
    }

    fn download(&self, req: HttpRequest) -> std::result::Result<Vec<u8>, String> {
        super::validate_url(&req.url)?;
        super::validate_headers(&req.headers)?;
        let method = reqwest::Method::from_bytes(req.method.as_bytes()).map_err(|e| {
            tr_default(
                Text::CoreErrorHttpBadMethod,
                &[("method", req.method.clone()), ("error", e.to_string())],
            )
        })?;
        let mut builder = self.client.request(method, &req.url);
        for (k, v) in &req.headers {
            builder = builder.header(k, v);
        }
        if let Some(body) = req.body {
            builder = builder.body(body);
        }
        // Mesmo teto do CurlClient para downloads grandes (300 s); o
        // connect-timeout de 10 s já está no builder do cliente.
        builder = builder.timeout(std::time::Duration::from_secs(300));
        let resp = builder.send().map_err(|e| {
            tr_default(
                Text::CoreErrorReqwestDownloadSend,
                &[("error", e.to_string())],
            )
        })?;
        // Espelha o CurlClient: status fora de 2xx é erro, não sucesso com
        // o corpo de erro da resposta.
        let status = resp.status();
        if !status.is_success() {
            return Err(tr_default(
                Text::CoreErrorHttpDownloadStatus,
                &[
                    ("status", status.as_u16().to_string()),
                    ("url", req.url.clone()),
                ],
            ));
        }
        let bytes = resp.bytes().map_err(|e| {
            tr_default(Text::CoreErrorReqwestReadBytes, &[("error", e.to_string())])
        })?;
        Ok(bytes.to_vec())
    }
}
