# Arquivos (`fs`) — **só categoria `root` aceita**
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
