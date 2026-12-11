# 2026-12-10 — Categorias find/load/root, vanilla.f, mods no meta, RULES.md fechado

Decisões em cards com o usuário (duas rodadas) + esta sessão inteira
de implementação. Resumo das decisões que viraram regra/estrutura:

## Taxonomia final: três categorias (`RULES.md`)

- **`find/`** — quem busca e baixa: `mojang.f` (jogo cru: versões +
  plano de download, **sem args**), `temurin.f` (candidatos de JVM),
  `modrinth.f` (fontes de conteúdo).
- **`load/`** — quem planeja/carrega: `vanilla.f` (novo: init vanilla
  com main/args/java_major de todas as eras; era o args do antigo
  `mojang.f`), `fabric/forge/neoforge/quilt.f` (modloader: baixa e
  planeja), `temurin.f` (lado load: `runtime_flags`, capacidade
  `runtime-load`, emparelhado com o download pelo `id` — o registro
  dedupa por `(pasta, id)`).
- **`root/`** — super API: `boot.f` (`start_on_boot`), `routine.f`
  (`is_routine` + `routine_sleep_time`), `utils.f` (novo: helpers
  exportados, qualquer driver chama via `register_call`).

Aceitação root: pasta `root/` **e** capacidade `root` no meta — só
então `fs`, `process.spawn/kill/wait` (novo) e `http.download`
(novo) são instalados e `start_on_boot`/`is_routine` são honrados.
Fluxo: boot do Rust → Fogo → todos os `start_on_boot` → serviços
`is_routine` → programa. Pastas antigas em disco: ignoradas, as
novas são semeadas.

## mods no meta + página de Conteúdo

- `meta.mods` (bool) lido genericamente → `DriverInfo.supports_mods`.
  `vanilla.f` declara `mods = false` (mas existe, pro dia em que o
  vanilla tiver suporte nativo); loaders de mod declaram `true`.
- `meta.default = true` marca o loader sem escolha (vanilla): o
  `LoaderRef` não conhece mais o nome "vanilla" — `kind` vazio
  resolve pro default do registro; o Play sempre busca o plano do
  loader efetivo (args vêm dele, prioridade de `java_major` dele).
- Conteúdo com loader sem `mods`: overlay "esta instância não
  suporta mods; mude o loader..." (chave nova `msg.mods_unsupported`
  nos 9 idiomas).
- `LoaderPlan` ganha `java_major`. Flags de JVM vêm do par `load`
  (`runtime-load`) do mesmo provedor; sem par, o download responde.

## RULES.md fechado (decisões dos cards)

- Fiscalização: **agentes relendo e auditando** o diff contra o
  `RULES.md` (sem teste automático de nomes).
- Código limpo/modular: responsabilidade nova = arquivo novo;
  arquivo >~800 linhas deve ser dividido.
- Licenças: `build.ps1` **falha** se dependência não tiver licença
  declarada ou fonte embutida sem cobertura no `OFL.txt`; a seção de
  fontes agora é preservada na regeneração do `LICENSES.md`.
- Migração: só em `.f` root, arquivo problemático pulado com log.
- Planos genéricos ficam no Rust; roots são a válvula de escape se a
  API genérica ficar velha. Natives: o Rust extrai (mecânica).
