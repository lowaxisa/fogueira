# 2026-12-10 — Instâncias por nome em `instances/<nome>/` (game dir direto), sem UUID no caminho

Pedido do usuário: instância **não** deve usar UUID no caminho; o
layout é `instances/<nome-da-instancia>/` e essa pasta **já é** o
game directory do Minecraft.

## O que mudou

- `Instance::dir()` = `<raiz>/instances/<folder>`; `game_dir()` = a
  própria pasta (sem subpasta `minecraft/`). O `folder` é slug do
  nome (`folder_slug`, campo persistido no `instance.json` p/ não
  mudar com edição manual do nome), alocado sem colisão na primeira
  gravação (`nome`, `nome-2`, ...). O UUID segue só como identidade
  interna (seleção na UI), nunca no caminho.
- Listagem varre `instances/` e filtra pelo `owner` do
  `instance.json`; apagar usuário também apaga as instâncias dele;
  renomear na edição move a pasta junto (realoca e renomeia o dir).
- `Instance::save` virou `&mut self` (aloca `folder`); `load` por id
  varre `instances/` casando id+owner; `load_dir` novo p/ listagem.

## Migração dos dados existentes (só em `.f`, regra do RULES.md)

`drivers/root/boot.f` (`start_on_boot`) ganhou `migrate_instances()`:
para cada `users/<dono>/instances/<uuid>/`, lê o `instance.json`,
slugifica o nome (via `utils.slug`, novo), move o conteúdo de
`minecraft/` pra `instances/<nome>/`, grava `folder` no json e
remove a pasta velha — arquivo quebrado é pulado com log, o resto
continua. Teste de migração no `boot.rs` cobre o layout completo.
