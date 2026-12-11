# Rede (`network`) — só com a capacidade `network`
- `http.request(req) -> { status, headers, body }`
  - `req.method` (padrão `"GET"`), `req.url` (**obrigatório**; repassada ao
    transporte do host), `req.headers` (mapa), `req.query` (mapa →
    URL-encoded), `req.body` (string). Resposta com `body` em string.
- `http.get(url, headers?)` — atalho para `GET`.
- `archive.json_at(url, entrada) -> value` — baixa o zip em `url` **no host**
  e devolve o JSON parseado de `entrada` dentro dele (ex.: JSONs dentro de
  instaladores zip). O driver nunca recebe bytes/binários.
- Sem `network`, os namespaces `http`/`archive` nem são instalados
  (`http.download` é exceção: vem da capacidade `root`, ver
  [`process-e-http-download.md`](process-e-http-download.md)).
