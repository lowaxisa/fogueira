# RULES.md — Regras de estado do projeto (invariantes)

> **É PROIBIDO o core (Rust) saber de qualquer linguagem, JVM,
> instalação ou drivers específicos.** Esta é regra de estado do
> repositório: vale para todo commit, toda sessão e todo agente.

## Quem sabe o quê

### Drivers `.f` sabem (tudo que varia)

- Fontes, loaders, runtimes e jogos: endpoints, esquemas de versão,
  downloads, checksums, flags de JVM e seus valores (inclusive heap),
  majors de Java, tratamento de natives, transformações de formatos.
- Como instalar cada coisa: o driver **descreve** o plano; o Rust só
  executa o plano genérico.
- Idiomas humanos: os textos são **dados** (`languages/*.json`)
  descobertos pelo `meta` de cada arquivo — o Rust não conhece nenhum
  idioma pelo nome.
- Rotinas de background e migrações: vivem em drivers `.f` da
  categoria `routines` (ver `AGENTS.md`), nunca no núcleo.
- Drivers conversam entre si pelo registro genérico
  (`core.register_call` / funções expostas por rotinas aceitas),
  nunca por nome fixo conhecido pelo Rust.

### Rust sabe (só o que nunca muda)

- **UI**: a casca gráfica (iced), telas, navegação, exibição de
  progresso e erros.
- **Gerenciamento básico**: contas, instâncias, configurações,
  persistência em disco, descoberta/registro de drivers por
  `meta()` + `capabilities`, execução genérica de planos (baixar
  URLs com hash do plano, escrever nos caminhos do plano, rodar
  processos com os argumentos do plano).
- **A linguagem Fogo**: lexer, parser, interpretador e a stdlib com
  mecanismos genéricos (`http`, `json`, `fs` escopado, `core`,
  `archive`, `str`, ...). Mecanismo novo só entra quando um driver
  precisar; a **regra** de uso fica no `.f`.

## Proibido no Rust

- Ramificar por nome/id de driver, fonte, loader, runtime ou jogo.
- Conhecer flags de JVM, majors de Java, nomes de placeholder
  específicos de um formato além dos definidos no contrato
  (`docs/FOGO/contratos.md`), ou decidir quando injetar argumento
  de lançamento que o driver não pediu.
- Conhecer qualquer idioma humano pelo nome ou conteúdo.
- Embutir sistema de migração/upgrade de formato (migração é rotina).
- Saber endpoints, esquemas de versão ou layouts de disco de
  qualquer serviço específico.

Exceção consciente (já documentada no `AGENTS.md`): nomes de
**formatos públicos** em disco (`fabric.mod.json`, `mods.toml`,
`pack.mcmeta`, `modrinth.index.json`, coordenadas Maven,
placeholders do manifesto do Minecraft) são especificações de
arquivo agnósticas de driver — o Rust pode reconhecê-los como
vocabulário genérico do plano, nunca como lógica de um driver.

## Teste rápido antes de qualquer mudança

Pergunte: "se o usuário trocar o driver `.f`, isso no Rust continua
correto sem recompilar?" Se não, a lógica pertence ao driver.
