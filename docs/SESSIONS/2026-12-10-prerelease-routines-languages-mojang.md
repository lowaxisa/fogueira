# 2026-12-10 — Fase pré-lançamento: rotinas, idiomas por meta, mojang todas as eras

**Fase pré-lançamento — polimento, refatoração e adição** para a 0.1.1,
feita e commitada em partes (testando a cada parte).

## Commits desta sessão

1. `feat(i18n)`: idiomas descobertos do disco pelo `meta` (inclui o
   overlay de criar instância no Explorar e o botão "Forçar reescrita
   das linguagens padrão" da sessão anterior).
2. `feat(routines)`: categoria `routines` de drivers `.f` (background),
   API `core.register_call`/`allow_register_call_functions`, `fs`
   escopado à raiz, e a migração de idiomas como rotina em `boot.f`.
3. `fix(mojang)`: todas as eras de argumentos (rd → 26.x).
4. `docs`: PLAN + FOGO + esta sessão.

## 1. Idiomas sem nenhum conhecido pelo núcleo

Cada `languages/*.json` declara um bloco `meta`
(`id`, `name`, `default`, `aliases`). `Language` virou struct de dados
descoberta varrendo `languages/` (`available_languages`): sem variantes,
sem `ALL`, sem aliases hardcoded — `resolve_language` casa id/alias do
`meta` (sem caixa) e cai para o `meta.default`. `settings.language`
vazio = padrão descoberto. Soltar/editar um JSON em `languages/` e rodar
de novo basta — nada recompila (testado com idioma custom só em disco).
Arquivos antigos sem `meta` continuam descobertos pelo stem do arquivo.
Os 9 shipped mantêm as 300 chaves (teste de paridade ignora o `meta` e
cobra id = stem + exatamente um `default`).

## 2. Categoria `routines` (background, sempre chamada)

- `drivers/routines/boot.f`: `boot(ctx)` roda **em todo boot** (após a
  semeadura, via `drivers::run_routines_boot` em `boot::ensure_defaults`).
- `drivers/routines/routine.f`: `routine(ctx)` roda a cada
  `interval_ms` do `meta()` (padrão 5000) no tick da GUI
  (`DriverRegistry::run_due_routines`, registro vivo no `App`).
- **Regra nova no `AGENTS.md`: nunca migração integrada ao núcleo.**
  Migração é rotina `.f` usando `fs`. A shipped `boot.f` injeta o
  `meta` em JSONs de idioma antigos preservando os textos (o upgrade
  que cheguei a embutir no Rust foi removido antes de commitar).
- API `fs` (só `routines`): `read/write/list/exists/mkdir/remove/rename`,
  caminhos relativos à raiz de dados (`..`/absoluto = erro). Outras
  categorias nem recebem o namespace.
- API `core` (todos podem chamar): `core.register_call(registro,
  função, args)` com retorno — a função recebe antes dos args
  `call_filepath`/`call_fileregister` (caminho/`meta.id` do chamador).
  `core.allow_register_call_functions([...])` declara, no topo do
  `.f`, as funções expostas; só rotinas expõem (honrado só na
  categoria). Rotina chama rotina e a si mesma: para isso o
  `Interpreter` virou `&self` + `Cell` (sem borrow conflitante) e
  `FogoModule::call_nested` não reinicia os limites. Testes cobrem
  chamada entre drivers, auto-chamada recursiva, allowlist, `fs` fora
  da categoria/da raiz, `boot` e periódico vencido/não vencido.

## 3. `mojang.f` em todas as eras (rd → 26.x)

Testado ao vivo baixando **só manifestos/JSONs de versão** (nada de
jars): `rd-160052`, alpha/beta, 1.2.5–1.12.2 (legado), 1.13.2–1.21.5
(`arguments`), `26.4` (Java 25). Correções no driver:

- Legado sem `javaVersion` (era 1.6.x: 1.6.1/1.6.2/1.6.4/13w36a) declara
  `java_major = 8` (o host assumia 17).
- Placeholders legados normalizados: `${auth_session}` →
  `${auth_access_token}`, `${game_assets}` → `${assets_root}`.
- Teste live ignorado `live_plan_por_era_de_args` permanente
  (`crates/core/tests/mojang_driver.rs`), 19 versões, ~13s.

Limitação restante (registrada no PLAN §8): lançar pré-1.6 exige do
host a cópia virtual/de recursos — o cliente antigo lê arquivos flat
de `--assetsDir`, não a loja hasheada. O plano/args já estão certos.

## Verificação

`cargo fmt --all`, `cargo check --workspace`, `cargo test --workspace`
e `cargo clippy --workspace --all-targets` verdes após cada parte;
teste live do mojang rodado com `--ignored`.

## Próximos passos

- Usuário roda o exe e testa: idioma custom em `languages/` (aparece
  no seletor sem recompilar) e o overlay no Explorar.
- Revisão nativa do wording das traduções novas antes da 0.1.1.
- Futuro: rotinas do usuário para adaptar o que o launcher não suporta
  nativamente (o registro + `fs` estão prontos para isso).
