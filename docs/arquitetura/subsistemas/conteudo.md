# Gerenciamento de conteúdo

Aplica-se a **Mods**, **Resource Packs**, **Shaders** e **Modpacks**.
Cada arquivo instalado tem uma entrada no índice (proveniência):
`{ source, project_id, version_id, filename, sha1, enabled, kind, name }`.

Operações por item:

1. **Excluir** — remove o arquivo do diretório e do índice.
2. **Desativar** — "esconde o pacote para que na inicialização ele não seja
   visível ao jogo". Implementação: renomear/estender o arquivo para que o
   jogo o ignore:
   - Mods: `Foo.jar` → `Foo.jar.disabled`.
   - Resource packs / shaders (`.zip`/pasta): `<nome>.zip` → `<nome>.zip.disabled`.
   - Guardar `enabled=false` no índice para a UI indicar e permitir **reativar**
     (renomear de volta). A UI marca visualmente como desativado.
3. **Checar atualização** — consultar a fonte pela versão mais nova compatível
   (loader + versão do MC) e comparar; se houver, botão "Atualizar"
   (baixa nova, remove antiga, atualiza índice).
   A checagem roda em segundo plano ao montar/atualizar a lista de
   conteúdo; sem versão nova, nenhum botão aparece.

**Leitura de metadados (de dentro do jar/zip):**

- Fabric: `fabric.mod.json` → `id`, `version`, `depends.minecraft` (range),
  `depends.fabricloader`, `depends.<mod>`.
- Quilt: `quilt.mod.json`.
- Forge: `META-INF/mods.toml` → `[[mods]] modId`, `version`,
  `[[dependencies.<id>]] modId="minecraft" versionRange="[1.20,1.21)"`.
- NeoForge: `META-INF/neoforge.mods.toml`.
- Resource packs: `pack.mcmeta` (`pack_format`, ranges por versão).
- Shaders: geralmente Iris/OptiFine; sem metadado de versão padronizado →
  tratar como "desconhecido" (não desativar automaticamente).

`content/version_range.rs` implementa faixas estilo Maven
(`[1.20,1.21)`, `>=1.20 <1.21`, `1.20.x`, `*`).

Custo de leitura/escrita: `read_mod_metadata` abre o zip **uma vez** por jar
e sonda as 4 entradas (`fabric.mod.json`, `quilt.mod.json`,
`META-INF/mods.toml`, `META-INF/neoforge.mods.toml`); a instalação de
modpack grava o índice em lote (`record_install_many`: um load+save só —
numa falha no meio, o lote parcial já baixado é gravado antes do erro).
