//! Rede da stdlib Fogo (`http.*`/`archive.*`) — capacidade `network`.
//! Extraído de `stdlib.rs`: responsabilidade única — transporte HTTP.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::super::value::Value;
use super::json::from_json;
use super::{arg, as_string, err, map_get, map_of, native};
use crate::fogo::error::FogoError;
use crate::fogo::interp::{Env, env_define};
use crate::http::{HttpClient, HttpRequest, HttpResponse};
use crate::languages::{Text, tr_default};

/// Memo de uma entrada só de `archive.json_at`: a URL da última
/// descarga + os bytes, p/ chamadas consecutivas à mesma URL
/// (ex.: o pareamento forge/neoforge) baixarem uma vez por carga.
type ArchiveMemo = Rc<RefCell<Option<(String, Rc<Vec<u8>>)>>>;

pub(super) fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn append_query(url: &mut String, query: &Value) -> Result<(), FogoError> {
    let Value::Map(pairs) = query else {
        return Err(err(tr_default(Text::CoreErrorFogoQueryNotMap, &[])));
    };
    let mut rendered = Vec::new();
    for (key, value) in pairs.borrow().iter() {
        let text = match value {
            Value::Str(s) => s.to_string(),
            Value::Number(n) => format!("{n}"),
            Value::Bool(b) => b.to_string(),
            Value::Nil => continue,
            other => {
                return Err(err(tr_default(
                    Text::CoreErrorFogoQueryValue,
                    &[("type", other.type_name().to_string())],
                )));
            }
        };
        rendered.push(format!("{}={}", percent_encode(key), percent_encode(&text)));
    }
    if !rendered.is_empty() {
        url.push(if url.contains('?') { '&' } else { '?' });
        url.push_str(&rendered.join("&"));
    }
    Ok(())
}

fn headers_from(value: Option<Value>) -> Result<Vec<(String, String)>, FogoError> {
    let mut headers = Vec::new();
    if let Some(Value::Map(map)) = value {
        for (key, value) in map.borrow().iter() {
            let text = match value {
                Value::Str(s) => s.to_string(),
                Value::Number(n) => format!("{n}"),
                Value::Bool(b) => b.to_string(),
                other => {
                    return Err(err(tr_default(
                        Text::CoreErrorFogoHeaderInvalid,
                        &[
                            ("key", key.clone()),
                            ("type", other.type_name().to_string()),
                        ],
                    )));
                }
            };
            headers.push((key.clone(), text));
        }
    }
    Ok(headers)
}

fn response_value(resp: HttpResponse) -> Value {
    let headers = resp
        .headers
        .into_iter()
        .map(|(k, v)| (k, Value::str(v)))
        .collect::<Vec<_>>();
    let headers = map_of(headers);
    map_of(vec![
        ("status", Value::Number(resp.status as f64)),
        ("headers", headers),
        ("body", Value::str(resp.body)),
    ])
}

fn http_request(client: &Rc<dyn HttpClient>, args: Vec<Value>) -> Result<Value, FogoError> {
    let opts = arg(&args, 0, "http.request")?;
    let url =
        map_get(opts, "url").ok_or_else(|| err(tr_default(Text::CoreErrorFogoUrlRequired, &[])))?;
    let mut url = as_string(&url, "http.request")?;
    let method = match map_get(opts, "method") {
        Some(value) => as_string(&value, "http.request")?,
        None => "GET".to_string(),
    };
    if let Some(query) = map_get(opts, "query") {
        append_query(&mut url, &query)?;
    }
    let headers = headers_from(map_get(opts, "headers"))?;
    let body = match map_get(opts, "body") {
        Some(Value::Nil) | None => None,
        Some(Value::Str(s)) => Some(s.to_string()),
        Some(other) => {
            return Err(err(tr_default(
                Text::CoreErrorFogoBodyNotString,
                &[("type", other.type_name().to_string())],
            )));
        }
    };
    let response = client
        .request(HttpRequest {
            method,
            url,
            headers,
            body,
        })
        .map_err(err)?;
    Ok(response_value(response))
}

fn http_get(client: &Rc<dyn HttpClient>, args: Vec<Value>) -> Result<Value, FogoError> {
    let url = as_string(arg(&args, 0, "http.get")?, "http.get")?;
    let headers = headers_from(args.get(1).cloned())?;
    let response = client
        .request(HttpRequest {
            method: "GET".to_string(),
            url,
            headers,
            body: None,
        })
        .map_err(err)?;
    Ok(response_value(response))
}

fn archive_json_at(
    client: &Rc<dyn HttpClient>,
    memo: &ArchiveMemo,
    args: Vec<Value>,
) -> Result<Value, FogoError> {
    use std::io::Read as _;

    let url = as_string(arg(&args, 0, "archive.json_at")?, "archive.json_at")?;
    let entry_name = as_string(arg(&args, 1, "archive.json_at")?, "archive.json_at")?;
    let bytes: Rc<Vec<u8>> = {
        let hit = memo
            .borrow()
            .as_ref()
            .and_then(|(cached_url, bytes)| (cached_url == &url).then(|| bytes.clone()));
        match hit {
            Some(bytes) => bytes,
            None => {
                let req = HttpRequest {
                    method: "GET".to_string(),
                    url: url.clone(),
                    headers: Vec::new(),
                    body: None,
                };
                let downloaded = client.download(req).map_err(|e| {
                    err(tr_default(
                        Text::CoreErrorFogoArchiveDownload,
                        &[("url", url.clone()), ("error", e.to_string())],
                    ))
                })?;
                let rc = Rc::new(downloaded);
                *memo.borrow_mut() = Some((url.clone(), rc.clone()));
                rc
            }
        }
    };
    let cursor = std::io::Cursor::new(bytes.as_slice());
    let mut archive = zip::ZipArchive::new(cursor).map_err(|e| {
        err(tr_default(
            Text::CoreErrorFogoArchiveInvalidZip,
            &[("url", url.clone()), ("error", e.to_string())],
        ))
    })?;
    let mut entry = archive.by_name(&entry_name).map_err(|e| {
        err(tr_default(
            Text::CoreErrorFogoArchiveEntry,
            &[("entry", entry_name.clone()), ("error", e.to_string())],
        ))
    })?;
    let mut text = String::new();
    entry.read_to_string(&mut text).map_err(|e| {
        err(tr_default(
            Text::CoreErrorFogoArchiveRead,
            &[("entry", entry_name.clone()), ("error", e.to_string())],
        ))
    })?;
    let json = serde_json::from_str(&text).map_err(|e| {
        err(tr_default(
            Text::CoreErrorFogoArchiveInvalidJson,
            &[("error", e.to_string())],
        ))
    })?;
    Ok(from_json(json))
}

/// Instala os namespaces da capacidade `network` (`http` +
/// `archive`) — antes do topo, só p/ quem a declara (capacidade
/// sondada do `meta()`). Mescla no mapa `http` existente (um
/// `root`+`network` já pode ter `download` da super API — não pode
/// ser apagado).
pub fn install_network(globals: &Env, http: Rc<dyn HttpClient>) {
    if crate::fogo::interp::env_get(globals, "http").is_none() {
        env_define(globals, "http", Value::map(HashMap::new()));
    }
    let Some(Value::Map(map)) = crate::fogo::interp::env_get(globals, "http") else {
        return;
    };
    let mut map = map.borrow_mut();
    let client_request = http.clone();
    map.insert(
        "request".to_string(),
        native(move |args| http_request(&client_request, args)),
    );
    let client_get = http.clone();
    map.insert(
        "get".to_string(),
        native(move |args| http_get(&client_get, args)),
    );
    drop(map);

    let mut archive_map = HashMap::new();
    let archive_memo: ArchiveMemo = Rc::new(RefCell::new(None));
    archive_map.insert(
        "json_at".to_string(),
        native(move |args| archive_json_at(&http, &archive_memo, args)),
    );
    env_define(globals, "archive", Value::map(archive_map));
}
