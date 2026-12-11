# Modpacks

- Formato **`.mrpack`**: zip com `modrinth.index.json`
  (`files[]` com `path`, `downloads[]`, `hashes`, `env`) + `overrides/`.
- O host (`content/mod.rs::install_modpack` + página Explorar) cria a
  instância, deriva MC/loader das `dependencies` (genérico: tira o sufixo
  `-loader` e confirma o driver `loader` no registro), baixa `files` com
  SHA-1 e extrai `overrides`/`client-overrides`.
