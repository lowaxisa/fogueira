// Driver de jogo Mojang (capacidade `game`).
// Contrato: docs/FOGO.md §6.5 (game_versions + game_plan).

function meta()
  return { api = 1, id = "mojang", name = "Mojang (vanilla)",
           capabilities = ["game"] }
end

local function fetch_json(url)
  local res = http.request({ method = "GET", url = url })
  if res.status != 200 then error("HTTP " .. tostring(res.status) .. " em " .. url) end
  return json.parse(res.body)
end

local function rule_matches(rule, ctx)
  local osr = rule.os
  if osr != nil then
    if osr.name != nil and osr.name != ctx.os then return false end
    if osr.arch != nil and osr.arch != ctx.arch then return false end
  end
  local feats = rule.features
  if feats != nil then
    for _, key in keys(feats) do
      local want = feats[key]
      local have = false
      if ctx.features != nil and ctx.features[key] != nil then
        have = ctx.features[key]
      end
      if have != want then return false end
    end
  end
  return true
end

local function rules_allow(rules, ctx)
  if rules == nil then return true end
  if len(rules) == 0 then return true end
  local allowed = false
  for _, rule in rules do
    if rule_matches(rule, ctx) then
      allowed = rule.action == "allow"
    end
  end
  return allowed
end

local function flatten_args(list, ctx)
  local out = []
  for _, value in list do
    if type(value) == "string" then
      push(out, value)
    elseif type(value) == "map" then
      if rules_allow(value.rules, ctx) then
        local inner = value.value
        if type(inner) == "string" then
          push(out, inner)
        elseif type(inner) == "list" then
          for _, item in inner do
            push(out, item)
          end
        end
      end
    end
  end
  return out
end

function game_versions(ctx)
  local manifest = fetch_json("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
  local out = []
  for _, entry in manifest.versions do
    push(out, { id = entry.id, type = entry.type, url = entry.url, sha1 = entry.sha1 })
  end
  return out
end

function game_plan(ctx)
  local manifest = fetch_json("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
  local entry = nil
  for _, candidate in manifest.versions do
    if candidate.id == ctx.version_id then entry = candidate end
  end
  if entry == nil then error("versão '" .. ctx.version_id .. "' não encontrada") end

  local ver = fetch_json(entry.url)
  local plan = {}
  plan.version_id = ver.id
  plan.main_class = ver.mainClass
  plan.java_major = nil
  if ver.javaVersion != nil then plan.java_major = ver.javaVersion.majorVersion end

  plan.jvm_args = []
  plan.game_args = []
  if ver.arguments != nil then
    if ver.arguments.jvm != nil then plan.jvm_args = flatten_args(ver.arguments.jvm, ctx) end
    if ver.arguments.game != nil then plan.game_args = flatten_args(ver.arguments.game, ctx) end
  end

  plan.client = nil
  if ver.downloads != nil then plan.client = ver.downloads.client end

  plan.libraries = []
  if ver.libraries != nil then
    for _, lib in ver.libraries do
      if rules_allow(lib.rules, ctx) then
        local item = { name = lib.name }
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
    plan.asset_index = { id = ver.assetIndex.id, url = ver.assetIndex.url }
  end

  return plan
end
