# Fogo — sub-linguagem de drivers

O **Fogo** (`.f`) é a linguagem em que se escrevem os **drivers** do Fogueira:
tudo que varia no ecossistema Minecraft (fontes de conteúdo, loaders,
runtimes de JVM, manifesto do jogo) é descrito em Fogo; o núcleo Rust só
executa a mecânica estável (download, hash, extração, classpath, launch, UI).

> **Regra de ouro:** o driver **descreve**, o Rust **executa**. Driver `.f`
> nunca escreve em disco, extrai arquivos ou roda processos — só faz
> HTTP/JSON e devolve dados/planos declarativos. **Exceção consciente:**
> drivers da categoria `root` (serviços de background) recebem a API
> `fs` escopada à raiz de dados para tarefas de manutenção como
> migrações de formato — a regra vive no `.f`, o núcleo só expõe o
> mecanismo genérico (ver [`root.md`](contratos/root.md)).
