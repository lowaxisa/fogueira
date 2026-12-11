# 2026-12-11 — Regra dos 600 + responsabilidade única, modularização e correções críticas de docs/variáveis

## Objetivo

Auditoria do `RULES.md` com subagentes (build `build.ps1` + launcher
aberto durante a leitura) encontrou: teto de ~800 já estourado em 2
arquivos, drift factual em docs (`stdlib.md` sobre `register`, ARCH
prometendo ETag/retomada inexistentes) e variáveis de ambiente do
programa ignoradas em parte do caminho (`FOGUEIRA_HOME` no bootstrap
portátil, `FOGUEIRA_NO_PORTABLE` na resolução de raiz). Esta sessão
corrige só isso + modulariza; o restante da auditoria (symlink
pendente do `fs`, `${version_type}` fixo, `safe_text` em inputs)
ficou registrado como limitação/backlog, fora desta rodada.

## Regra nova (RULES.md §"Código limpo e modular no Rust")

- **Responsabilidade única por arquivo:** uma responsabilidade
  nomeável em uma frase; se a descrição precisar de "e", extrair
  módulo novo.
- **Teto de 600 linhas por arquivo de produção** (era ~800): passou,
  dividir na mesma tarefa. Testes em módulo `tests` separado não
  contam; 500–600 só recebe código da mesma responsabilidade.
- `AGENTS.md` ganhou o ponteiro para a regra (sem duplicar o texto).

## Modularização (antes → depois, nenhum `.rs` de produção > 600)

| Arquivo | Antes | Depois |
|---|---:|---|
| `fogo/parser.rs` | 941 | `parser/{mod 203, guards 162, stmt 210, expr 400}` |
| `fogo/stdlib.rs` | 852 | `stdlib/{mod 250, pure 283, network 243, json 74, tests 47}` |
| `fogo/interp.rs` | 643 | `interp/{mod 455, call 83, index 131}` |
| `drivers.rs` | 668 | `drivers.rs` 514 + `drivers/{seed 106, routines 86}` |
| `languages.rs` | 752 | `languages.rs` 468 + `languages/{seed 59, tests 238}` |
| `gui/app/mod.rs` | 741 | `app/mod.rs` 558 + `app/{message 114, text 56, subscription 43}` |
| `gui/app/content_jobs.rs` | 604 | 512 + `app/content_scan.rs` 98 |

Critério de corte: uma responsabilidade por arquivo novo (tetos do
parser em `guards`, comandos vs. expressões; serialização JSON vs.
rede vs. builtins puros na stdlib; seed/rotinas fora do registro;
testes fora de `languages.rs`; scan fora dos jobs de conteúdo).
Reexportações preservam os caminhos públicos (`drivers::ensure_*`,
`languages::ensure_*`, `stdlib::{install_pure,install_network}`,
`app::{Message, subscription}`); visibilidade intra-módulo via
`pub(super)` onde o split exigiu. `cargo test --workspace` verde e
`cargo fmt --all` aplicado. Fora do teto por definição: os arquivos
só de teste (`crates/core/tests/minecraft_install.rs`, 684 linhas, é
teste de integração — monitorar, não é produção).

## Variáveis do programa corrigidas

- **Bootstrap portátil × `FOGUEIRA_HOME`:** `portable_bootstrap` e
  `portable_intended` (`gui/main.rs`) agora respeitam a raiz explícita
  — com `FOGUEIRA_HOME` setado, nada de autocópia nem deleção do exe
  original (helper único `home_set()`, também usado no fallback).
- **`FOGUEIRA_NO_PORTABLE` em `Paths::resolve`** (`core/paths.rs`):
  com a flag, exe dentro de `fogueira/` já não força a raiz portátil;
  cai em `ProjectDirs`. Helpers `env_flag`/`home_env` no core.
- **`meta.default` na seleção de download:** `first_with_capability`
  (`drivers.rs`) agora prefere o driver `default = true` do meta —
  antes valia o primeiro da varredura (`game`/`runtime`).
- **Idioma do usuário no scan de conteúdo:** o job captura `texts`
  como os demais e usa `tr(...)` em vez de `tr_default` no erro
  `CoreErrorNoLoaderDriver` (`app/content_scan.rs`).

## Docs críticos corrigidos na mesma tarefa

- `docs/FOGO/stdlib.md`: sem a capacidade `register`, o namespace nem
  é instalado e chamar `function_export` no topo derruba o load
  (era "a lista é ignorada") — alinhado a `contratos.md` §6.7.
- `docs/ARCH.md`: removida a promessa de cache por ETag e de retomada
  (`.part`/Range) — marcados como **não implementados** em §5.2 e §2;
  contagem de chaves i18n saiu do ARCH (dono é o STATUS); §5.7 de
  capacidades resumido a ponteiro para `contratos.md`/`RULES.md`.
- Árvores ARCH §3.2/§3.3 e `docs/FOGO/implementacao.md` §8/§9
  atualizadas para os novos submódulos (parser/, interp/, stdlib/,
  drivers seed/routines, languages seed/tests, app message/text/
  subscription/content_scan).

## Próximos passos / pendências conscientes

- Rebuild via `build.ps1` para o artefato `dist/` refletir a
  modularização (o exe aberto durante a sessão é o build anterior).
- Backlog da auditoria (não bloqueante, fora desta rodada): symlink
  pendente no `fs` (fail-open em `canonical_within`), combinações de
  capacidades `root+module`/`root+runtime` sem semântica definida,
  `${version_type}` fixo no launch, `safe_text` fora dos `text_input`.
- Publicar o split de docs (ARCH/STATUS/sessão) — ainda untracked no
  working tree junto ao WIP anterior.
