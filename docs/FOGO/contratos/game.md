# Capacidade `game` (manifesto e plano de instalação)

O driver sabe **como instalar** a versão: onde fica o manifesto, como achar a
versão e como montar o plano normalizado. O núcleo só executa a mecânica
estável (download, hash, extração, classpath, launch).

```lua
function game_versions(ctx) -> [ { id, type, url, sha1? } ] end  -- obrigatória
function game_plan(ctx) -> plan end                              -- obrigatória
```

- `ctx` de `game_plan`: `{ version_id, os, arch, features }` (`os` nos nomes
  da origem, ex.: `windows`/`osx`/`linux`).
- `plan` retornado:

```json
{
  "version_id": "26.4",
  "main_class": "net.minecraft.client.main.Main",
  "java_major": 21,
  "jvm_args": ["..."],
  "game_args": ["..."],
  "client": {"url": "...", "sha1": "...", "size": 123},
  "libraries": [
    {"name": "g:a:1", "artifact": {"path": "...", "url": "...", "sha1": "..."},
     "classifiers": {"natives-windows": {"path": "...", "url": "..."}},
     "natives": {"windows": "natives-windows"}}
  ],
  "asset_index": {"id": "26.4", "url": "...",
                  "objects_url": "https://.../{prefix}/{hash}"}
}
```

- O driver já filtra `rules` (libraries/args inaplicáveis não entram no plano)
  e achata args (strings e `{rules, value}`). O host substitui os
  placeholders `${auth_player_name}`, `${version_name}`, `${game_directory}`,
  `${assets_root}`, `${assets_index_name}`, `${auth_uuid}`,
  `${auth_access_token}`, `${user_type}`, `${version_type}`, `${clientid}`,
  `${auth_xuid}`, `${classpath}`, `${natives_directory}`, `${launcher_name}` e
  `${launcher_version}`; depois baixa/verifica tudo, extrai natives do
  classifier do SO e lança. A URL de cada objeto de asset é montada do modelo
  `objects_url` do plano (`{prefix}`/`{hash}`).
- Versões legadas (pré-1.13) não têm `arguments`: nelas o driver do jogo
  divide a string `minecraftArguments` em `game_args` (`jvm_args` fica
  vazio; o trio `-cp`/`${classpath}`/main class é declarado pelo loader
  de init — ver [`loader.md`](loader.md) — e o host só substitui placeholders, anexando as
  flags de runtime/instância antes dele).
- Natives nas versões atuais vêm como libraries separadas
  (`<coord>:natives-<os>` com `rules`): entram como artifacts comuns no
  classpath e o LWJGL extrai; o campo `natives` legado (mapa OS→classifier)
  segue suportado pelo host quando presente.
- Eras de argumentos (testado ao vivo, rd → 26.x): `arguments {jvm, game}`
  de 1.13 em diante; antes, `minecraftArguments` (string única) vira
  `game_args` com placeholders legados normalizados pelo driver
  (`${auth_session}` → `${auth_access_token}`, `${game_assets}` →
  `${assets_root}`) e `java_major = 8` quando a versão não declara
  `javaVersion` (era 1.6.x). `os.version` de `rules` não é avaliado pelo
  driver (sem efeito prático nos dados atuais).

- **Shipped:** `mojang.f` (`find/`, capacidade `game`): versões via
  `version_manifest_v2`, plano só de download (client/libraries/assets);
  args de lançamento são do loader de init (`load/vanilla.f` ou loader de
  mods).
