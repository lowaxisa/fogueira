# 2026-12-11 — Registro vira builtin direto; namespaces por união de capacidades do meta

## Objetivo

Simplificar o modelo de capacidades do Fogo (decisão do usuário):
a capacidade `register` some — `function_export`/`function_call`
viram **builtins diretos**, chamados sem namespace e sem gate;
os demais namespaces passam a ser resolvidos do `meta()` sondado
(dados do registro) por **tabela única capacidade→namespace**,
compondo por união quando um `.f` declara várias capacidades.
Isso resolve a semântica indefinida dos combos (`root`+`runtime`
instalava dois `fs`, o último vencia) sem precedência especial
por combinação: a única precedência é a do escopo do `fs`.

## Modelo novo

| Capacidade | Libera |
|---|---|
| `network` | `http`/`archive` (sem `http.download`) |
| `root` (só em `root/`) | super API: `fs` gravável da raiz de dados + `process` + `path` + `http.download` |
| `runtime` (sem `module`) | `fs` read-only de `java/` + `path` |
| `module` | nenhum namespace — só o marcador de domínio (`c != "module"`) |
| — (builtins) | puros + `function_export`/`function_call` diretos, de todos |

- Resolver: `ModuleGates::from_capabilities(caps, in_root_dir,
  data_root)` em `fogo/mod.rs` — chamado pelo loader com as
  capacidades sondadas do `meta()`. Combo `root`+`runtime`: um
  `fs` só, o gravável da raiz (o read-only fica subsumido).
  `network` é ortogonal; `module` não revoga namespace das
  outras capacidades do mesmo `.f` (só tira do domínio).
- A condição de pasta do `root` (`root/` + capacidade `root`)
  foi **mantida**: pasta também é dado do registro. Cap `root`
  em outra pasta continua sem super API.
- Namespace `register` **removido** (e `core` já não existia):
  `register.function_call`/`register.function_export` antigos
  quebram em runtime após o upgrade. Sem shim de compat: o seed
  nunca sobrescreve, então raízes antigas precisam forçar a
  recriação dos drivers padrão em Configurações (registrado em
  `docs/STATUS.md` → Limitações).

## Mudanças

- `crates/core/src/fogo/stdlib/register.rs` (novo): `ModuleApiState`,
  `CallRegistry` e os builtins `function_export`/`function_call`
  (`install_register_builtins`, sempre instalado — inclusive na
  sonda do `meta()`). Saiu do `stdlib/mod.rs`, que só reexporta.
- `crates/core/src/fogo/mod.rs`: `ModuleGates` novo
  (`network`/`fs_root`/`fs_read_only`/`super_api`) +
  `from_capabilities`; instalação em escopo único de `fs`.
- `crates/core/src/drivers.rs`: fim de `can_use_register` e do
  gate manual; gates via resolver; o registro publica a lista
  `function_export` de **todo** driver (qualquer pasta).
- Derivados shipped: `boot.f`/`routine.f` perdem a cap
  `"register"`; `utils.f` fica com `capabilities = []`; chamadas
  `register.function_*` → diretas. Textos de erro `register.*`
  → `function_*` nos 9 JSONs de idioma.
- Testes (`drivers::tests`): renomeado para
  `registry_uses_builtin_register_and_capability_namespaces` —
  builtin funciona sem capacidade (driver `plain`), root exporta
  como qualquer um, combo `root`+`runtime`+`network` grava na
  raiz de dados com `path.exists` presente, e `runtime`+`module`
  não ganha `fs`. `cargo test --workspace` verde, zero warnings,
  `cargo fmt --all` aplicado.

## Docs (mesma tarefa)

- `RULES.md` §"Namespaces por capacidade" reescrita (tabela +
  união + builtin de registro) e ajuste no parágrafo de `misc/`.
- `AGENTS.md` (invariante do registro/namespaces),
  `docs/FOGO/{contratos,stdlib,drivers,README,evolucao,implementacao}.md`,
  `docs/ARCH.md` (árvore + ponteiros) — contrato detalhado só em
  `docs/FOGO/`, regra só no `RULES.md`, sem duplicar.
- `docs/STATUS.md`: parágrafo da v2 no presente do modelo novo,
  "O que já funciona" atualizado, limitação de combos **definida**
  (união) e nota de upgrade do `register.*` nas Limitações.
  Sessões antigas não foram reescritas (são histórico).
