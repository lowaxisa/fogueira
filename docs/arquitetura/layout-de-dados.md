# Layout de dados em disco

Raiz de dados, por precedência: `FOGUEIRA_HOME` quando definida; senão a
pasta `fogueira/` ao lado do exe (modo portátil, desligável com
`FOGUEIRA_NO_PORTABLE=1`); senão `ProjectDirs`
(Windows: `%APPDATA%\Fogueira\...`). Tudo fica na raiz, inclusive o temp
HTTP (`cache/http-tmp`); nenhum caminho absoluto é persistido por padrão.

```
<root>/
  accounts.json
  users/<username>/      # escopo por usuário (nome literal)
    settings.json        # preferências DESTE usuário (isoladas por conta)
  instances/<nome>/        # pasta global das instâncias (slug do nome); é o game dir
    instance.json          # Instance (dono, versão, loader, configs próprias)
    mods/
    resourcepacks/
    shaderpacks/
    config/
    saves/
    logs/
    .fogueira-content.json # índice de proveniência (opcional por instância)
    versions/<id>/         # plano + client jar DESTA instância
  java/<major>/<distro>/   # JVMs baixadas
  libraries/               # layout Maven deduplicado
  assets/
    indexes/<id>.json
    objects/<2hex>/<hash>
  versions/<id>/           # cache global de versões vanilla
  cache/                   # downloads temporários/metadados
  logs/
  drivers/               # todos os drivers .f (semeados no boot)
    find/                #   quem busca e baixa (jogo, JVMs, conteúdo)
    load/                #   quem planeja/carrega (init vanilla/loaders, flags JVM)
    root/                #   super API (fs/process/download, start_on_boot/is_routine)
    misc/                #   código qualquer/lib (ganha `module` no loader; fora do domínio)
  languages/             # idiomas da UI (um JSON por idioma; padrão pelo meta.default)
```
