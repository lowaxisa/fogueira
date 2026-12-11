# Super API (`process`/`http.download`) — só `root` aceito
- `process.spawn(argv, cwd?) -> handle`: `argv` é lista (`[programa, args...]`);
  `cwd` relativo à raiz de dados. Nome sem separador é resolvido pelo PATH.
- `process.kill(handle) -> boolean`, `process.wait(handle) -> código`.
- `http.download(url, destino, sha1?)`: grava em `destino` relativo à raiz
  de dados (cria pastas), conferindo o hash quando informado.
