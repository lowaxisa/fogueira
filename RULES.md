# RULES.md — Regras de estado do projeto (invariantes)

> **É PROIBIDO o core (Rust) saber de qualquer linguagem, JVM,
> instalação ou drivers específicos.** Esta é regra de estado do
> repositório: vale para todo commit, toda sessão e todo agente.

> **Este arquivo só tem regras de estado** (quem pode saber o quê,
> o que é proibido, o que é obrigatório). Documentação do projeto
> (arquitetura, status, exemplos, contratos detalhados) **nunca**
> mora aqui — vive em `docs/status/`, `docs/arquitetura/`, `docs/FOGO/`,
`docs/linguagens/`, `docs/build/`, `docs/SESSIONS/` e `AGENTS.md`.

## Seguir as regras é obrigatório (e fiscalizado por leitura)

- Antes de qualquer mudança, **leia este arquivo** (e o `AGENTS.md`).
- Depois de mexer, **audite o próprio diff contra estas regras** —
  usando subagentes para isso quando a mudança for grande. Se a
  auditoria achar violação, corrija antes de concluir/commitar.
  Sem auditoria, não feche a tarefa.
- Toda tarefa com mais de um passo mantém uma lista de TODO viva:
  crie no começo, mantenha exatamente um item `in_progress`, atualize
  imediatamente ao concluir ou cancelar cada item e nunca encerre com
  item pendente. Atualizar o TODO faz parte de cada passo — não é um
  passo separado.

## Quem sabe o quê

### Drivers `.f` sabem (tudo que varia), por categoria de pasta

As pastas em `drivers/<categoria>/` são **organização** (intenção
do arquivo); o Rust as usa para identificar os drivers dos papéis
de domínio:

- **`find/`** — quem busca e baixa: endpoints, esquemas de versão,
  checksums, o que baixar. Só aqui um driver é candidato aos
  papéis de download (jogo, JVM, fontes).
- **`load/`** — quem planeja/carrega: init do jogo e de cada
  modloader, lado *load* das JVMs (flags). Cada loader sabe como
  carregar a instância e emitir os args do contrato.
  - `meta.mods = true/false` declara se carrega mods; quem não
    carrega não ganha a página de Conteúdo.
  - `meta.default = true` marca o driver usado quando nada foi
    escolhido. O Rust resolve pelo meta, nunca por nome.
  - Pares download/load do mesmo provedor vivem um em `find/` e
    outro em `load/`; o núcleo emparelha pelo `id` do meta ou
    pelo runner `default = true`, sem conhecer nome nenhum.
  - Drivers com a capacidade `runtime` enxergam a pasta das JVMs
    em somente-leitura (`fs` escopado a `java/`) e sondam
    existência de caminho absoluto (`path.exists`, só o teste):
    olham e devolvem caminho — não executam nem mexem em nada.
- **`root/`** — serviços e super API (detalhe abaixo).
- **`misc/`** — código qualquer/lib (ex.: biblioteca escrita em
  Fogo por terceiros): pode declarar qualquer capacidade, mas o
  Rust **ignora** ali na seleção de domínio (um driver de loader
  em `misc/` nunca aparece como loader). O mecanismo é genérico:
  tudo em `misc/` ganha a capacidade **`module`** automaticamente
  no loader (única exceção por pasta, concentrada lá), e a
  seleção de domínio filtra por capacidade
  (`c != "module"`) — declarar `module` em qualquer pasta tira
  o driver do domínio do mesmo jeito, sem ninguém checar pasta.
  Só é acessível por busca específica no registro (`meta.id`),
  via builtin `function_call` (de todos, sem capacidade).

### A categoria `root` (poder total, declarado no meta)

Um arquivo em `drivers/root/` **só é root aceito** se declarar a
capacidade `root` no `meta()`; só então tem acesso à super API:

- `fs` escopado à raiz de dados inteira (`fogueira/` toda);
- `process.spawn/kill/wait` (processos do sistema);
- `http.download` (baixar coisas pra dentro da raiz);
- sonda `path.exists` (caminho absoluto, só existência — leitura
  continua sendo do `fs` escopado).

(Usar o registro **não** é poder de root: é a capacidade
`register`, abaixo.)

E só root aceito pode declarar no meta os args especiais de serviço:

- `start_on_boot = true` → o núcleo chama a função `start_on_boot(ctx)`
  em todo boot;
- `is_routine = true` → depois do boot, o serviço de timers chama a
  função `routine(ctx)` a cada `routine_sleep_time` ms do meta.

Os `root` são a **válvula de escape**: o que a API genérica do
Rust não cobre se supre com driver `root` — nunca remendo de
conhecimento específico no núcleo.

### Namespaces por capacidade (`network`, `root`, `runtime`, `module`)

Toda capacidade que libera algo libera um **namespace** — sem a
capacidade, o namespace nem é instalado (presença, como o `fs`).
A liberação é resolvida do `meta()` sondado (dados do registro)
por uma tabela única capacidade→namespaces; várias capacidades
no mesmo `.f` **somam por união**, sem precedência especial —
a única é a do `fs`: no combo `root`+`runtime` vale o escopo
gravável da raiz de dados (o read-only de `java/` subsumido),
nunca o último namespace a ser instalado.

- `network` → namespaces `http` e `archive`. (`http.download`
  escreve arquivo: continua sendo da capacidade `root`.)
- `root` (só em `root/`) → `fs` gravável na raiz de dados,
  `process`, `path`, `http.download`.
- `runtime` (sem `module`) → `fs` somente-leitura de `java/`
  e `path`.
- `module` → **nenhum namespace**: é o marcador genérico de
  lib/módulo fora do domínio. A seleção de domínio filtra
  `c != "module"`; `misc/` ganha a capacidade automaticamente
  no loader, e declará-la em qualquer pasta tem o mesmo efeito.
- Registro entre módulos **não é capacidade**: `function_export`
  e `function_call` são builtins diretos, de todos, como `len`
  e `push` — exportar/chamar não exige capacidade nenhuma (a
  sondagem do `meta()` não derruba o load por registro).
  O namespace **`core`** não existe mais.
- Builtins puros, sem namespace ou com namespace comum
  (`len`, `push`, `json.*`, `str.*`, …), são de todos, sem gate.

O contrato detalhado de cada namespace vive em `docs/FOGO/`
— não duplicar aqui.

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
  mecanismos genéricos, com namespaces gated por capacidade
  (acima). Mecanismo novo só entra quando um driver precisar; a
  regra de uso fica no `.f`.

### Idiomas humanos são dados

Textos de UI vivem em `languages/*.json`, descobertos pelo `meta`
de cada arquivo (`id`/`name`/`default`/`aliases`). O Rust não
conhece nenhum idioma pelo nome nem conteúdo. Exceção consciente:
o idioma padrão **embutido** (sempre selecionado pelo `meta.default`,
nunca por nome) é fallback quando a resolução em disco via
`tr_default` falha por caminhos irresolvíveis **ou** quando nenhum
`meta.default` é descoberto em disco; o caminho normal é o JSON
semeado em disco.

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

Categorias antigas em disco são **ignoradas**; o boot semeia as
pastas novas (`find/`, `load/`, `root/`, `misc/`) onde faltarem. Não migrar pasta por
código Rust — se um dia precisar, é rotina `root` (regra acima).

## Documentação: tudo documentado, sempre

- **Cada coisa é documentada, e a doc é atualizada na mesma
  tarefa** — mudar comportamento, contrato, estrutura, função da
  stdlib, capacidade ou regra sem atualizar a doc competente é
  tarefa **incompleta**, no mesmo nível de não ter teste.
- A doc de cada tema mora **fora daqui**: um fato tem **um** arquivo
  dono (mapa completo em `AGENTS.md` → "Documentação") e os outros
  só linkam, nunca repetem. **Nunca** documentação de projeto neste
  arquivo — só a regra.
- **Um documento, um tema:** cada arquivo de doc trata de **um** assunto
  nomeável. Se a descrição precisar de "e" ("release **e** arquitetura",
  "drivers **e** GUI"), divida em arquivos por tema e linke entre eles;
  nunca fale de dois assuntos diferentes no mesmo documento.
- **Docs fatiadas e sem índice:** a documentação é dividida por tema em
  arquivos `.md` com nome **descritivo** do assunto, dentro da pasta geral
  do assunto quando ela existir (ex.: `docs/FOGO/`, `docs/linguagens/`,
  `docs/build/`, `docs/SESSIONS/`).
  Não criar arquivo-índice (`PLAN`, `README` de listagem, sumário): cada
  arquivo cobre seu tema e linka diretamente os documentos relacionados.
- Achou doc desatualizada ao mexer? Corrija na mesma tarefa —
  drift de doc é bug.

## Código limpo e modular no Rust

- **Responsabilidade única por arquivo:** cada arquivo `.rs` faz
  **uma** responsabilidade nomeável em uma frase — se a descrição
  precisar de "e" ("registro **e** rotinas", "seed **e** carga"),
  a segunda responsabilidade vai para **arquivo/módulo novo**.
  Responsabilidade nova nunca despejada num arquivo já grande.
- **Teto de 600 linhas por arquivo de produção:** passou de 600,
  dividir por responsabilidade **na mesma tarefa** (checagem de
  olho na revisão/auditoria por agentes). Testes moram em módulo
  `tests` separado (`#[cfg(test)] mod tests;`) e não contam para
  o teto do arquivo de produção — mas teste inline que empurra o
  arquivo para cima do teto é sinal de extrair o módulo de testes.
  Arquivo entre 500–600 linhas só recebe mais código da **mesma**
  responsabilidade.
- Identificadores em inglês; comentários/docs em português.
- Core sem GUI; erros tipados com `Display`/`Error` manuais localizados
  via `languages::Text` (sem dependência `thiserror`), sem `panic!`
  em caminho de dados.

## Licenças: o build carrega a de tudo

- `LICENSES.md` é **regenerado pelo build** (`build.ps1`, do grafo
  do Cargo) e embutido na página Sobre.
- **O build (`build.ps1`) falha** se qualquer dependência resolvida não tiver
  licença declarada, ou se alguma fonte embutida
  (`crates/gui/assets/fonts/*.ttf`) não tiver sua licença no
  `OFL.txt` ao lado dela. Esse gate roda no `build.ps1`; `cargo build`/
  `cargo test` simples não executam a checagem de licenças.
- Fonte nova no repo = arquivo + licença dela no mesmo commit
  (texto OFL completo em `crates/gui/assets/fonts/OFL.txt`).

## Teste rápido antes de qualquer mudança

Pergunte: "se o usuário trocar o driver `.f`, isso no Rust continua
correto sem recompilar?" Se não, a lógica pertence ao driver.
E a segunda: "isso está escrito em algum `.f`?" — se a resposta for
"está só no Rust", volte e mova.
