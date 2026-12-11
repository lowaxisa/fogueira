# Descoberta e resolução

Lista de idiomas: [`linguagens_suportadas.md`](linguagens_suportadas.md).

Todo `*.json` em `languages/` é lido pelo `meta` do próprio arquivo
(`id`, `name`, `default`, `aliases`). O Rust **não conhece idioma pelo
nome**: soltar um JSON novo na pasta basta, sem recompilar.

- O idioma ativo é o id salvo no `settings.json` **do usuário**.
- Sem escolha do usuário, vale o arquivo com `meta.default`.
- A busca aceita `meta.id` ou alias, sem diferenciar maiúsculas.
- Id desconhecido ou vazio resolve para o padrão.
- O dicionário é cacheado por `(raiz, idioma)` e invalidado por
  fingerprint dos arquivos; editar o JSON em disco é lido na próxima vez.
- Existe um JSON embutido de fallback para quando a resolução em disco
  falha por caminhos irresolvíveis ou quando nenhum `meta.default` é
  descoberto. O caminho normal é sempre o arquivo semeado em disco.
