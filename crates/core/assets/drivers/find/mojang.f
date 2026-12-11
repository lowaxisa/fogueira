// Driver de download do Minecraft cru (categoria `find`, capacidade
// `game`): versões e o plano de download (client, libraries, assets).
// Os argumentos de lançamento são do loader de init (`load/vanilla.f`
// ou o loader de mods), nunca deste arquivo.
// Contrato: docs/FOGO/contratos.md §6.5 (game_versions + game_plan).

function meta()
  return { id = "mojang", name = "Mojang (vanilla)",
           capabilities = ["game", "network"] }
end

function fetch_json(url)
  res = http.request({ method = "GET", url = url })
  if res.status != 200 then error("HTTP " .. tostring(res.status) .. " em " .. url) end
  return json.parse(res.body)
end

function rule_matches(rule, ctx)
  osr = rule.os
  if osr != nil then
    if osr.name != nil and osr.name != ctx.os then return false end
    if osr.arch != nil and osr.arch != ctx.arch then return false end
  end
  feats = rule.features
  if feats != nil then
    for _, key in keys(feats) do
      want = feats[key]
      have = false
      if ctx.features != nil and ctx.features[key] != nil then
        have = ctx.features[key]
      end
      if have != want then return false end
    end
  end
  return true
end

function rules_allow(rules, ctx)
  if rules == nil then return true end
  if len(rules) == 0 then return true end
  allowed = false
  for _, rule in rules do
    if rule_matches(rule, ctx) then
      allowed = rule.action == "allow"
    end
  end
  return allowed
end

function game_versions(ctx)
  manifest = fetch_json("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
  out = []
  for _, entry in manifest.versions do
    push(out, { id = entry.id, type = entry.type, url = entry.url, sha1 = entry.sha1 })
  end
  return out
end

function game_plan(ctx)
  manifest = fetch_json("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
  entry = nil
  for _, candidate in manifest.versions do
    if candidate.id == ctx.version_id then entry = candidate end
  end
  if entry == nil then error("versão '" .. ctx.version_id .. "' não encontrada") end

  ver = fetch_json(entry.url)
  plan = {}
  plan.version_id = ver.id
  // JSON cru para o host herdar args de loaders que estendem esta versão.
  plan.version_json = ver
  plan.main_class = ver.mainClass
  plan.java_major = nil
  if ver.javaVersion != nil then plan.java_major = ver.javaVersion.majorVersion end

  // Só download: argumentos de lançamento são do loader de init.
  plan.jvm_args = []
  plan.game_args = []
  if plan.java_major == nil and ver.minecraftArguments != nil then
    plan.java_major = 8
  end

  plan.client = nil
  if ver.downloads != nil then plan.client = ver.downloads.client end

  plan.libraries = []
  if ver.libraries != nil then
    for _, lib in ver.libraries do
      if rules_allow(lib.rules, ctx) then
        item = { name = lib.name }
        if lib.downloads != nil then
          item.artifact = lib.downloads.artifact
          item.classifiers = lib.downloads.classifiers
        end
        item.natives = lib.natives
        push(plan.libraries, item)
      end
    end
  end

  plan.asset_index = nil
  if ver.assetIndex != nil then
    plan.asset_index = {
      id = ver.assetIndex.id,
      url = ver.assetIndex.url,
      sha1 = ver.assetIndex.sha1,
      objects_url = "https://resources.download.minecraft.net/{prefix}/{hash}",
    }
  end

  return plan
end
