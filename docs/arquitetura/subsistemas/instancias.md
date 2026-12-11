# Instâncias

- `Instance { name, folder, game_version, loader, java_major_override, java_path, java_args, owner }` (`java_args` = argumentos da JVM editáveis por instância; contrato em [`runtime.md`](../../FOGO/contratos/runtime.md)). **Sem campo id/UUID**: a pasta é a identidade — `folder` é o slug do nome fixado na primeira gravação (renomear o `instance.json` à mão não move a pasta); UUID é só da conta do jogador.
- Escopo por usuário lógico, pasta global: as instâncias vivem em
  `<raiz>/instances/<nome>/` (o próprio game dir, sem subpasta); a GUI
  lista as do usuário ativo (filtro pelo `owner` do `instance.json`) e
  cada instância guarda suas próprias configs (Java) em `instance.json`.
- Diretórios: `instances/<nome>/{mods,resourcepacks,shaderpacks,...}` (game dir direto).
- `Instance::new(name, game_version, owner)`, `load_dir(dir)`, `save`
  e helpers de diretório já existem. Layout antigo (`users/<owner>/instances/<uuid>/minecraft/`)
  e o `settings.json` legado da raiz (→ `users/<ativo>/settings.json`) são migrados no boot pela rotina `root/boot.f` (migração em `.f`, nunca no Rust).
