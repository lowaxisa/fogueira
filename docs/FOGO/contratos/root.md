# Capacidade `root` (serviços de background, super API)

Drivers em `drivers/root/*.f` são **roots**: serviços com a super API
(`fs` na raiz de dados inteira, `process.spawn/kill/wait`,
`http.download`). **Aceite como root** só quem está na pasta `root/`
**e** declara `root` em `capabilities` no `meta` — só ele recebe a
super API e roda `start_on_boot`/`routine` (se declarar no meta).
Arquivos shipped:

- **`boot.f`** — meta `start_on_boot = true`; `start_on_boot(ctx)` roda **em todo boot**, depois da semeadura
  de defaults e antes de a GUI carregar idiomas/configurações.
- **`routine.f`** — meta `is_routine = true` + `routine_sleep_time`;
  `routine(ctx)` roda **a cada `routine_sleep_time`** (do
  `meta()` do arquivo; padrão 5000ms sem declaração) no tick da GUI.
- **`utils.f`** — libzinha de helpers exportados (sem capacidade
  nenhuma; não é serviço `root`: sem super API/`start_on_boot`/
  `routine` — mora em `root/` mas só exporta helpers via builtin
  `function_call`), pra não repetir código.

Qualquer outro `.f` em `root/` também pode declarar
`start_on_boot`/`is_routine` no meta e é chamado do mesmo jeito.
`ctx = { root = "<raiz de dados>" }`. Erro num serviço é logado e não
derruba o boot nem os outros. É aqui que mora **toda migração de
formato** (o núcleo não embute nenhuma): a shipped `boot.f` injeta o
bloco `meta` em JSONs de idioma antigos, preservando os textos, e
migra o layout de instâncias e o `settings.json` legado da raiz.
Roots são o caminho para o usuário adaptar em `.f` o que o launcher
não suporta nativamente, sem recompilar — a válvula de escape se a
API genérica do Rust ficar velha demais.

**Super API:** só esta categoria recebe `fs`, `process`,
`http.download` e `path.exists` da stdlib. Escopos e operações são os de
[`stdlib/visao-geral.md`](../stdlib/visao-geral.md) (dono do namespace). `http.download` é da
capacidade `root` (escreve arquivo) e independe de `network`;
`http.request`/`get` e `archive.json_at` são da capacidade `network`,
declarada à parte.
