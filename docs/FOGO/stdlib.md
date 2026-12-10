## 5. Biblioteca padrão (fornecida pelo host)

Funções globais disponíveis aos drivers:

### Rede
- `http.request(req) -> { status, headers, body }`
  - `req.method` (padrão `"GET"`), `req.url` (**obrigatório**; repassada ao
    transporte do host), `req.headers` (mapa), `req.query` (mapa →
    URL-encoded), `req.body` (string). Resposta com `body` em string.
- `http.get(url, headers?)` — atalho para `GET`.

### Arquivos (leitura via host)
- `archive.json_at(url, entrada) -> value` — baixa o zip em `url` **no host**
  e devolve o JSON parseado de `entrada` dentro dele (ex.: JSONs dentro de
  instaladores zip). O driver nunca recebe bytes/binários.

### JSON / ambiente / URL
- `json.parse(s) -> value` (erro se inválido)
- `json.encode(v) -> string`
- `env.get(name) -> string|nil` (só variáveis com prefixo `FOGUEIRA_`)
- `url.encode(s) -> string` (percent-encoding)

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

> **Sandbox:** sem acesso a arquivos/processos; `env.get` restrito a
> `FOGUEIRA_*`; limites do interpretador de passos (5_000_000 nós avaliados)
> e profundidade de chamada (200) para evitar loops/abuso. Tempo e tamanho
> de rede ficam no transporte do host (`HttpClient`: timeouts do curl/
> reqwest), não no interpretador.

