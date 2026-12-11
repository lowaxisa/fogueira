# Biblioteca padrão

Builtins puros (`len`, `type`, `tostring`, `tonumber`, `push`, `keys`,
`range`, `error`, `assert` e os namespaces `json`/`str`/`url`/`env`/
`log`) são de todos, sem gate. Namespaces de capacidade só existem
para quem declara a capacidade (presença pós-meta, como o `fs`).

> **Sandbox:** sem acesso a arquivos/processos — **exceto** o namespace
> `fs` dos drivers `root` (escopado à raiz de dados, sem `..`), a
> super API `process.*`/`http.download` do `root` aceito, a
> visão read-only `fs`/`path` dos drivers `runtime` e a rede
> (`http`/`archive`) de quem declara `network`; namespaces de
> capacidade só existem pós-meta p/ quem os declara. `env.get`
> restrito a `FOGUEIRA_*`; limites do interpretador em
> [`implementacao.md`](../implementacao.md). Tempo e tamanho de rede ficam no
> transporte do host (`HttpClient`: timeouts do curl/reqwest), não no
> interpretador.
