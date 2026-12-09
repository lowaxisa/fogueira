# Fogo — sub-linguagem de drivers

Esta página é o **índice**. A especificação completa foi dividida por tema
em [`docs/FOGO/`](FOGO/README.md):

- [Visão geral e capacidades](FOGO/README.md)
- [Sintaxe (valores, léxico, gramática, semântica)](FOGO/sintaxe.md)
- [Biblioteca padrão](FOGO/stdlib.md)
- [Contratos de API por capacidade](FOGO/contratos.md)
- [Como escrever drivers](FOGO/drivers.md)
- [Implementação (Rust) e integração](FOGO/implementacao.md)
- [Regras para evoluir a linguagem](FOGO/evolucao.md)

Em resumo: drivers `.f` **descrevem** (fontes, loaders, runtimes e o jogo);
o núcleo Rust **executa** (download, hash, extração, classpath, launch, UI).
