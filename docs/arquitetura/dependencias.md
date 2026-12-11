# Dependências atuais

Workspace em camadas: `fogueira-base` (paths, erros, i18n, HTTP, logging),
`fogueira-fogo` (linguagem), `fogueira-core` (domínio; reexporta as duas) e
`fogueira` (GUI iced). Dependências externas: `serde`, `serde_json`, `uuid`,
`md-5`, `sha1`, `sha2`, `directories`, `zip`, `flate2`, `tar`, `iced` (GUI).
O transporte HTTP padrão é o `curl` do sistema (`http::CurlClient`, sem build
scripts); `reqwest` bloqueante fica atrás da feature `reqwest` propagada do
core para a base. Faixas de versão são próprias
(`content/version_range.rs`, estilo Maven + `~`/`^`).
Dependências comentadas no `Cargo.toml` da raiz (`tracing`, `tokio`,
`anyhow`, `semver`) seguem **não ativadas** — só entram quando um uso real
pedir. Build multiplataforma via `build.ps1`: argumentos em
[`docs/build/argumentos.md`](../build/argumentos.md), pipeline em
[`docs/build/pipeline.md`](../build/pipeline.md) e saídas em
[`docs/build/saidas.md`](../build/saidas.md); comandos em
[`AGENTS.md`](../../AGENTS.md) §Comandos — dono único dos comandos.
