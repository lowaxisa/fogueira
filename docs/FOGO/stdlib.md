## 5. Biblioteca padrão (fornecida pelo host)

Builtins puros (`len`, `type`, `tostring`, `tonumber`, `push`, `keys`,
`range`, `error`, `assert` e os namespaces `json`/`str`/`url`/`env`/
`log`) são de todos, sem gate. Namespaces de capacidade só existem
para quem declara a capacidade (presença pós-meta, como o `fs`).

### Rede (`network`) — só com a capacidade `network`
- `http.request(req) -> { status, headers, body }`
  - `req.method` (padrão `"GET"`), `req.url` (**obrigatório**; repassada ao
    transporte do host), `req.headers` (mapa), `req.query` (mapa →
    URL-encoded), `req.body` (string). Resposta com `body` em string.
- `http.get(url, headers?)` — atalho para `GET`.
- `archive.json_at(url, entrada) -> value` — baixa o zip em `url` **no host**
  e devolve o JSON parseado de `entrada` dentro dele (ex.: JSONs dentro de
  instaladores zip). O driver nunca recebe bytes/binários.
- Sem `network`, os namespaces `http`/`archive` nem são instalados
  (`http.download` é exceção: vem da capacidade `root`, abaixo).

### JSON / ambiente / URL
- `json.parse(s) -> value` (erro se inválido)
- `json.encode(v) -> string`, `json.encode_pretty(v) -> string`
- `env.get(name) -> string|nil` (só variáveis com prefixo `FOGUEIRA_`)
- `url.encode(s) -> string` (percent-encoding)

### Registro entre módulos — builtins diretos, sem capacidade
- `function_call(registro, função, args) -> valor` — chama
  uma função **exportada** (registro = `meta.id` do alvo), com
  retorno. `args` é um array (ou `nil`). A função chamada recebe
  sempre, antes dos seus argumentos, `call_filepath` (caminho do
  `.f` chamador) e `call_fileregister` (`meta.id` do chamador).
  Função não exportada/alvo inexistente é erro. É builtin como
  `len`/`push`: todo `.f` pode chamar, sem capacidade nenhuma.
- `function_export(["nome", ...])` — no topo do `.f`,
  declara quais funções **deste** arquivo vão ao registro. Também
  builtin de todos (qualquer pasta, `misc/` inclusa): nenhuma
  capacidade libera o registro, e chamar no topo nunca derruba
  o load por causa disso.
- Não existem namespaces `register` nem `core`. A capacidade `module` existe
  mas **não libera namespace**: é o marcador "lib fora do
  domínio" — `misc/` ganha `module` automaticamente no loader
  e a seleção de domínio do Rust filtra `c != "module"`
  (ver `contratos.md` §6.8).

### Arquivos (`fs`) — **só categoria `root` aceita**
Aceita = arquivo em `drivers/root/` **e** `capabilities` com
`"root"` no `meta`. Caminhos relativos à **raiz de dados**
(absoluto/`..`/symlink que escapa = erro; nada fora dela). Drivers
não aceitos nem recebem o namespace.
- `fs.read(path) -> string`, `fs.write(path, conteúdo)` (cria os pais),
  `fs.list(path) -> [nomes]` (ordenado), `fs.exists(path) -> boolean`,
  `fs.mkdir(path)`, `fs.remove(path)` (arquivo ou árvore; recusar a
  própria raiz), `fs.rename(de, para)`.
- `fs.list_recursive(path) -> [caminhos]` — fundo a partir de `path`,
  separador `/` (a visão read-only dos drivers `runtime` usa esta
  sobre `java/`; sem escrita/mkdir/remove/rename nela).

### Super API (`process`/`http.download`) — só `root` aceito
- `process.spawn(argv, cwd?) -> handle`: `argv` é lista (`[programa, args...]`);
  `cwd` relativo à raiz de dados. Nome sem separador é resolvido pelo PATH.
- `process.kill(handle) -> boolean`, `process.wait(handle) -> código`.
- `http.download(url, destino, sha1?)`: grava em `destino` relativo à raiz
  de dados (cria pastas), conferindo o hash quando informado.

### Sonda de caminho (`path`) — só `runtime` e `root`
- `path.exists(caminhoAbsoluto) -> boolean` — só testa existência
  (não lê nem lista). Instalado **só** para drivers com capacidade
  `runtime` (procurar o `java` do sistema) e para `root` aceito;
  qualquer outro driver nem recebe o namespace.

### Strings / utilidades
- `len(x)` — tamanho de string/lista ou nº de chaves do mapa.
- `type(x)` — `"nil" | "boolean" | "number" | "string" | "list" | "map" | "function"`.
- `tostring(x)`, `tonumber(x)`
- `str.split(s, sep) -> list`, `str.join(list, sep) -> string`
- `str.lower(s)`, `str.upper(s)`, `str.trim(s)`, `str.replace(s, from, to)`
- `str.contains(s, sub)`, `str.starts_with(s, prefix)`
- `push(list, value)` — adiciona ao fim (muta a lista).
- `keys(map) -> list`
- `range(n) -> list` — `[0, 1, ..., n-1]`

### Diagnóstico
- `log.info(msg)`, `log.warn(msg)`, `log.error(msg)`
- `assert(cond, msg?)`
- `error(msg)` — aborta o driver com erro.

> **Sandbox:** sem acesso a arquivos/processos — **exceto** o namespace
> `fs` dos drivers `root` (escopado à raiz de dados, sem `..`), a
> super API `process.*`/`http.download` do `root` aceito, a
> visão read-only `fs`/`path` dos drivers `runtime` e a rede
> (`http`/`archive`) de quem declara `network`; namespaces de
> capacidade só existem pós-meta p/ quem os declara. `env.get`
> restrito a `FOGUEIRA_*`; limites do interpretador de passos (5_000_000 nós
> avaliados) e profundidade de chamada (200) para evitar loops/abuso. Tempo
> e tamanho de rede ficam no transporte do host (`HttpClient`: timeouts do
> curl/reqwest), não no interpretador.

