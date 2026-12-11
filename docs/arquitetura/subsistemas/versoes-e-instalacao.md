# Versões e instalação vanilla

O driver `game` (`mojang.f`, capacidade `game`) sabe buscar manifesto/JSON da
versão, filtrar `rules` e devolver um **plano normalizado** (`game_plan`); o
núcleo executa as etapas abaixo (download, hash, extração, launch).

1. `GET https://piston-meta.mojang.com/mc/game/version_manifest_v2.json` →
   lista de versões + URL do JSON de cada uma.
2. Baixar o **JSON da versão** (`versions/<id>/<id>.json`) com:
   `downloads.client` (jar + sha1 + size), `assetIndex`, `libraries`,
   `mainClass`, `arguments` (jvm/game), `javaVersion.majorVersion`,
   `complianceLevel`.
3. **Libraries:** avaliar `rules` (os/arch/features). Cada lib tem
   `downloads.artifact` (path Maven + URL + sha1). Natives: zips com
   `classifiers`/`natives` a extrair.
4. **Assets:** baixar `assetIndex.url`; para cada objeto, se ausente baixar
   de `https://resources.download.minecraft.net/<2primeiros>/<hash>` e
   verificar SHA-1. Layout `assets/objects/<2hex>/<hash>`.
5. **Client jar** no cache global (`versions/<id>/`, máx. 3 versões — as
   antigas são expulsas) e **copiado para dentro da instância**
   (`instances/<nome>/versions/<id>/<id>.jar`, plano
   `<id>.json` idem); libraries/assets continuam caches compartilhados.
6. Verificação por SHA-1 e tamanho; pular o que já existe e está válido.
7. Progresso agregado (bytes baixados / total, itens concluídos).

O download é idempotente (pula o que já existe e está válido): o host
baixa o corpo inteiro e escreve no destino.
