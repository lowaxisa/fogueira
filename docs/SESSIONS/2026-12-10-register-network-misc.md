# 2026-12-10 — Namespaces por capacidade (`register`/`network`), `misc/`, RULES só regras

## Objetivo

1. Namespace `core` some: o registro vira o namespace `register`,
   gated pela capacidade **`register`** (a capacidade `module`
   some). Toda capacidade que libera algo libera um namespace —
   até o `root` só tem os namespaces das suas capacidades.
2. Capacidade **`network`** libera `http`/`archive` (builtins
   puros seguem sem namespace, de todos).
3. Nova pasta **`misc/`** para código qualquer/lib em Fogo:
   pode declarar qualquer capacidade, mas o Rust a ignora na
   seleção de domínio (um `fabric.f` ali não aparece como loader).
4. `RULES.md` só com regras de estado — documentação de projeto
   nunca mora lá (mapa de docs foi para o `AGENTS.md`).

## Decisões de implementação

- Gates são por **presença** de namespace (instalação pós-`meta()`
  em `drivers.rs`, como o `fs`): `network` → `http`/`archive`;
  `register` → `register.function_call`; `root` (só em `root/`) →
  `fs` gravável/`process`/`path`/`http.download`; `runtime` (fora
  de `misc/`) → `fs` read-only de `java/` + `path`.
- Exceção necessária: `register.function_export` nasce no load
  (a declaração é no topo do `.f`, antes do `meta()` existir p/ o
  host) e só é honrada com a capacidade `register`.
- `http.download` é da capacidade `root` (escreve arquivo) e
  independe de `network` — sem `network`, o namespace `http`
  nasce só com `download` p/ roots aceitos.
- `find/`/`load/`/`root/` são organização: o Rust as usa p/
  identificar os papéis de domínio; `misc/` fora deles, só
  acessível por busca específica (`meta.id`) via registro.
- Shipped: `network` somado em mojang/temurin/modrinth/vanilla/
  fabric/quilt/forge/neoforge; `register` em boot/routine/utils
  (substituindo `module`); `generic_runner` intacto (só `runtime`).

## Verificação

- Agentes de leitura mapearam todos os namespaces da stdlib e o
  uso real de cada `.f` shipped antes da mudança (tabela
  capacidade→namespace sem quebrar driver).
- `cargo test --workspace`: 57 passed, 3 ignored (live);
  `cargo clippy`/`fmt` limpos. Auditoria do diff achou e foram
  corrigidos: `http.download` (root) era apagado quando a
  `network` instalava depois (agora mescla, com regressão no
  teste do registro), promoção via `by_id` de driver `misc/`
  em java/modpack (filtrada por `is_domain_driver`), e o
  `drivers.rs` dividido (testes para `drivers/tests.rs`, 569
  linhas no módulo).
- A sessão anterior (`module-register-docs-residues`) registrou a
  etapa intermediária (`core`/`module`) — superada por esta.
