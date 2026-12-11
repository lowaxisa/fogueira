# Sonda de caminho (`path`) — só `runtime` e `root`
- `path.exists(caminhoAbsoluto) -> boolean` — só testa existência
  (não lê nem lista). Instalado **só** para drivers com capacidade
  `runtime` (procurar o `java` do sistema) e para `root` aceito;
  qualquer outro driver nem recebe o namespace.
