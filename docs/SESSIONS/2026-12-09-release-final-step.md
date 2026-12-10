# FINAL STEP — release 0.1.0: auditoria, polimento e publicação

## Objetivo

Etapa final antes de publicar: ler o projeto inteiro (núcleo, GUI, docs,
drivers Fogo, segurança e portabilidade), corrigir o que bloqueava a
release, polir e deixar o commit de preparação para publicação. O
`PLAN.md` ganhou a seção **FINAL STEP** no §8 como registro.

## Auditoria (o que foi encontrado)

- **Publicação:** sem arquivo `LICENSE` (MIT só declarado no
  `Cargo.toml`/`README`), `README.md`/`LICENSES.md`/página Sobre não
  rastreados (checkout limpo não compilava), 3 chaves
  `language_picker.*` usadas pela UI ausentes nos dois JSONs (tela de
  idioma exibiria as chaves cruas).
- **Segurança HTTP:** `CurlClient` aceitava qualquer URL (inclusive
  virando opção do curl, e `file://` via `-L`), sem `--` antes da URL e
  sem teto de redirects; headers sem validação de CRLF.
- **Integridade:** `assetIndex.sha1` era descartado na origem (índice
  baixado/confiado sem hash); `&hash[..2]` podia panicar com hash
  multibyte; download de JVM aceitava checksum ausente; `sanitize_id`
  podia produzir `..`.
- **Portabilidade:** temp do curl em `std::env::temp_dir()` (fora da
  pasta `fogueira/`); falha de cópia no bootstrap lançava a cópia velha
  e apagava o exe novo; deleção do original via `cmd /C del` com path
  interpolado (Windows-only); presença de `FOGUEIRA_PORTABLE=0` também
  desligava o bootstrap; fallback `ProjectDirs` quando a cópia falhava.
- **GUI:** resultados do Explorar/versões/conteúdo não eram invalidados
  ao trocar fonte/tipo/instância (proveniência errada ao instalar).
- **Docs:** §3.3 desatualizado, `tokio` fantasma no §2/§5.3, idioma
  "vale ao salvar" vs. código, kind `world` e `download(ctx)`
  documentados mas inexistentes/não chamados, caminho errado de
  `version_range.rs`.
- **OK confirmado:** sem segredos no código/histórico; nenhuma
  ramificação por nome de driver no Rust; paridade EN/pt-BR dos JSONs
  (269 = 269); zip-slip coberto nas extrações e no conteúdo; jobs da
  GUI com geração/Dead corretos; sem `unwrap/expect` na GUI; nenhuma
  escrita do app fora da raiz de dados além dos pontos acima; nada de
  registro/shortcut/autostart; caminhos persistidos sem absolutos por
  padrão (`java_path`/`java_override` vazios).

## O que foi feito

- `LICENSE` (MIT) na raiz; cabeçalho no `LICENSES.md` (como regenerar);
  `README.md` reescrito: portabilidade, requisitos (`curl` no PATH, sem
  Java, escrita na pasta do exe), build e limitações da 0.1.0.
- i18n: `language_picker.title/search_ph/count` nos dois JSONs + nova
  `core.error.runtime_no_checksum`.
- HTTP: `validate_url`/`validate_headers` na borda (`http/mod.rs`,
  usados pelos dois clientes e pelos helpers); curl com
  `--proto`/`--proto-redir =http:https`, `--max-redirs 10`, `--`
  antes da URL. Testes novos em `http::tests`.
- Integridade: `PlanAssetIndex.sha1` (plano + `mojang.f`) conferido no
  download e no cache; objetos de asset exigem hash hex ASCII;
  `ensure_runtime` recusa download novo sem SHA-256 (fail-closed) e o
  `sanitize_id` nunca gera `.`/`..`; teto de 1M no `range()` do Fogo;
  coringa de `version_range` continua após o segmento coringa (+ testes).
- Portabilidade: bootstrap verifica cópia (soma de bytes == origem;
  "precisa copiar" = tamanho difere **ou** mtime maior); se a cópia
  falhar, o original roda no lugar com `FOGUEIRA_HOME=<exe>/fogueira`
  (nunca `ProjectDirs`, salvo `FOGUEIRA_NO_PORTABLE=1`); a deleção do
  original é feita pela cópia (`FOGUEIRA_DELETE_AFTER_START`, retry de
  60 s em thread, sem shell); envs aceitam `0`/`false`/`no` como
  desligado; temp HTTP em `<root>/cache/http-tmp`.
- GUI: `ExploreKindChanged`/`ExploreSourceChanged`/`SelectInstance`/
  `EditInstance` limpam `explore_results`/`explore_selected`/
  `explore_versions`/`installed_content` e descartam `project_versions_rx`.
- Docs: correções de coerência no `PLAN.md` (§2, §3.3, §4, §5.3, §5.6,
  §5.7, §6), `FOGO/contratos.md` (`world` fora, `download(ctx)`
  reservado), `AGENTS.md` (status FINAL STEP), esta sessão.

## Decisões

- **Não** reescrever fail-open de hash em libraries/processors de
  loader nem allowlist de host/IP do Fogo nesta etapa: são desenho
  (driver omisso ≠ endpoint comprometido; `.f` é código do usuário) e
  viraram limitação documentada da 0.1.0 no PLAN/README. Corrigido o que
  era fechamento barato e verificável (JVM, asset index, curl, paths).
- Sem confirmação de exclusão na GUI e validação ao vivo de
  Forge/NeoForge: fora de escopo de polimento mecânico; documentados.
- Raiz fora do modo portátil continua existindo só para dev
  (`FOGUEIRA_NO_PORTABLE=1`); no uso normal o fallback portátil é
  forçado pelo `main.rs`.

## Verificação

- `cargo test --workspace`: 42 verdes (40 + 2 de `http::tests`), 1 live
  ignorado. `clippy --workspace --all-targets`, `fmt --all --check` e
  `cargo check -p fogueira-core --features reqwest` verdes.
- `cargo build --release -p fogueira` + smoke portátil: exe copiado
  para pasta temporária fora do repo; ao rodar, cria `fogueira/` ao
  lado, copia a si mesmo, apaga o original e semeia os dados só dentro
  dela (verificado por listagem da pasta).

## Próximos passos (pós-0.1.0)

- Validar Forge/NeoForge ao vivo (processors); Explorar contra APIs reais.
- Atualizar instância importada de modpack quando o pack mudar.
- Diálogo de confirmação nas exclusões da GUI; limite de profundidade
  do parser Fogo; fail-closed de hash em libraries/processors.
