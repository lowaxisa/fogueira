# RULES.md — Regras de estado do projeto (invariantes)

> **É PROIBIDO o core (Rust) saber de qualquer linguagem, JVM,
> instalação ou drivers específicos.** Esta é regra de estado do
> repositório: vale para todo commit, toda sessão e todo agente.

## Seguir as regras é obrigatório (e fiscalizado por leitura)

- Antes de qualquer mudança, **leia este arquivo** (e o `AGENTS.md`).
- Depois de mexer, **audite o próprio diff contra estas regras** —
  usando subagentes para isso quando a mudança for grande. Se a
  auditoria achar violação, corrija antes de concluir/commitar.
  Sem auditoria, não feche a tarefa.

## Quem sabe o quê

### Drivers `.f` sabem (tudo que varia), por categoria de pasta

Só três categorias, todas em `drivers/<categoria>/`:

- **`find/`** — quem busca e baixa: o jogo cru (ex.: `mojang.f`),
  as JVMs (lado download) e as fontes de conteúdo (ex.: `modrinth.f`).
  Endpoints, esquemas de versão, checksums, o que baixar.
- **`load/`** — quem planeja/carrega: o init do jogo vanilla
  (`vanilla.f`), cada modloader (fabric, forge, neoforge, quilt —
  que baixam o loader e planejam seu init) e o lado *load* das JVMs
  (flags). Cada loader sabe até como carregar a instância Java e
  emitir os args (main class, JVM/jogo, major).
  - `meta.mods = true/false` declara se carrega mods (vanilla é
    `false` hoje, mas `vanilla.f` existe: se um dia o vanilla tiver
    suporte nativo a mods, muda só o `.f`). A página de Conteúdo
    usa isso: sem suporte, overlay em vez da página.
  - `meta.default = true` marca o loader usado quando a instância
    não escolheu um (o init vanilla). O Rust resolve pelo meta,
    nunca por nome.
  - Pares download/load do mesmo provedor (ex.: JVM) vivem um em
    `find/` e outro em `load/`; o núcleo emparelha pelo `id` do meta
    ou pelo runner genérico marcado `default = true`
    (`generic_runner.f`), sem conhecer nome nenhum. Drivers com a
    capacidade `runtime` enxergam a pasta das JVMs a fundo em
    somente-leitura (`fs` escopado a `java/`, com `list_recursive`):
    olham e devolvem caminho — não executam nada nem mexem em nada.
- **`root/`** — a super API (detalhe abaixo). Inclui a libzinha
  `utils.f` com helpers exportados pra qualquer driver poder chamar
  via `core.register_call` e não repetir código.

### A categoria `root` (poder total, declarado no meta)

Um arquivo em `drivers/root/` **só é root aceito** se declarar a
capacidade `root` no `meta()`; só então tem acesso à super API:

- `fs` escopado à raiz de dados inteira (`fogueira/` toda);
- `process.spawn/kill/wait` (processos do sistema);
- `http.download` (baixar coisas pra dentro da raiz);
- expor funções ao registro (`core.allow_register_call_functions`)
  para qualquer driver chamar via `core.register_call`.

E só root aceito pode declarar no meta os args especiais de serviço:

- `start_on_boot = true` → o núcleo chama a função `start_on_boot(ctx)`
  em todo boot;
- `is_routine = true` → depois do boot, o serviço de timers chama a
  função `routine(ctx)` a cada `routine_sleep_time` ms do meta.

**Fluxo de boot:** o Fogueira acorda → sistema de boot do Rust →
inicializa o Fogo → chama todos os `start_on_boot` (sem ordem
definida) → inicia os serviços `is_routine` → começa o programa.

Os `root` são também a **válvula de escape** do projeto: os planos
genéricos ficam no Rust (abaixo), mas se um dia a API genérica do
Rust ficar velha demais, quem dá suporte/supre é um driver `root` —
nunca remendo de conhecimento específico no núcleo.

### Rust sabe (só o que nunca muda)

- **UI**: a casca gráfica (iced), telas, navegação, progresso/erros.
- **Gerenciamento básico**: contas, instâncias (catálogo: nome,
  versão do jogo, loader escolhido, java_args do usuário),
  configurações, persistência, descoberta/registro de drivers por
  pasta + `meta()`, e a **execução dos planos genéricos** que os
  drivers devolvem (baixar URLs com hash, escrever nos caminhos,
  extrair natives, montar classpath, trocar os placeholders do
  contrato, rodar o processo com os args do plano).
- **A linguagem Fogo**: lexer, parser, interpretador e stdlib de
  mecanismos genéricos (`http`, `json`, `archive`, `str`, `core`, e
  a super API gated por categoria `root`). Mecanismo novo só entra
  quando um driver precisar; a regra de uso fica no `.f`.

### Idiomas humanos são dados

Textos de UI vivem em `languages/*.json`, descobertos pelo `meta`
de cada arquivo (`id`/`name`/`default`/`aliases`). O Rust não
conhece nenhum idioma pelo nome nem conteúdo.

## Proibido no Rust

- Ramificar por nome/id de driver, fonte, loader, runtime ou jogo.
- Conhecer flags de JVM, majors de Java, ou decidir injetar argumento
  de lançamento que o driver não pediu. (Placeholders do manifesto
  são vocabulário do plano — lista no contrato `docs/FOGO/` — não
  conhecimento de jogo.)
- Conhecer qualquer idioma humano pelo nome ou conteúdo.
- Saber endpoints, esquemas de versão ou layouts de serviço específico.
- Embutir sistema de migração/upgrade de formato (ver abaixo).

Exceção consciente (também no `AGENTS.md`): nomes de **formatos
públicos** em disco (`fabric.mod.json`, `mods.toml`, `pack.mcmeta`,
`modrinth.index.json`, coordenadas Maven, placeholders do manifesto
do Minecraft) são especificações de arquivo — vocabulário genérico
do plano, nunca lógica de um driver.

## Migração de formato: só em `.f` (categoria `root`)

- **Nunca** migração/upgrade de formato embutida no Rust (ex.:
  reescrever arquivo antigo com campo novo).
- Migração é rotina `root`: `start_on_boot` (coisa de boot) ou
  `is_routine` (coisa periódica), usando a super API (`fs` etc.).
- Arquivo problemático (corrompido, formato inesperado) é **pulado
  com log** e o restante continua — nunca abortar o resto por um arquivo.

## Pastas antigas de drivers

Categorias antigas em disco (`games/`, `loaders/`, `sources/`,
`runtimes/`, `routines/`) são **ignoradas**; o boot semeia as pastas
novas (`find/`, `load/`, `root/`) onde faltarem. Não migrar pasta por
código Rust — se um dia precisar, é rotina `root` (regra acima).

## Código limpo e modular no Rust

- Responsabilidade nova = **arquivo/módulo novo**; nunca despejar
  lógica nova num arquivo já grande/godfile.
- Arquivo passando de ~800 linhas deve ser dividido por
  responsabilidade (checagem de olho na revisão/auditoria por agentes).
- Identificadores em inglês; comentários/docs em português.
- Core jurídico sem GUI; erros tipados (`thiserror`), sem `panic!`
  em caminho de dados.

## Licenças: o build carrega a de tudo

- `LICENSES.md` é **regenerado pelo build** (`build.ps1`, do grafo
  do Cargo) e embutido na página Sobre.
- **O build falha** se qualquer dependência resolvida não tiver
  licença declarada, ou se alguma fonte embutida
  (`crates/gui/assets/fonts/*.ttf`) não tiver sua licença no
  `OFL.txt` ao lado dela.
- Fonte nova no repo = arquivo + licença dela no mesmo commit
  (texto OFL completo em `assets/fonts/OFL.txt`).

## Teste rápido antes de qualquer mudança

Pergunte: "se o usuário trocar o driver `.f`, isso no Rust continua
correto sem recompilar?" Se não, a lógica pertence ao driver.
E a segunda: "isso está escrito em algum `.f`?" — se a resposta for
"está só no Rust", volte e mova.
