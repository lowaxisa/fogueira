// Driver de jogo Mojang (capacidade `game`).
// Contrato: docs/FOGO.md §6.5 (game_versions + game_plan).

function meta()
  return { id = "mojang", name = "Mojang (vanilla)",
           capabilities = ["game"] }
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

function flatten_args(list, ctx)
  out = []
  for _, value in list do
    if type(value) == "string" then
      push(out, normalize_token(value))
    elseif type(value) == "map" then
      if rules_allow(value.rules, ctx) then
        inner = value.value
        if type(inner) == "string" then
          push(out, normalize_token(inner))
        elseif type(inner) == "list" then
          for _, item in inner do
            push(out, normalize_token(item))
          end
        end
      end
    end
  end
  return out
end

// Placeholders sem substituto no host viram os nomes atuais/{}.
function normalize_token(token)
  if type(token) != "string" then return token end
  token = str.replace(token, "${user_properties}", "{}")
  return token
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
  plan.main_class = ver.mainClass
  plan.java_major = nil
  if ver.javaVersion != nil then plan.java_major = ver.javaVersion.majorVersion end

  plan.jvm_args = []
  plan.game_args = []
  if ver.arguments != nil then
    if ver.arguments.jvm != nil then plan.jvm_args = flatten_args(ver.arguments.jvm, ctx) end
    if ver.arguments.game != nil then plan.game_args = flatten_args(ver.arguments.game, ctx) end
  elseif ver.minecraftArguments != nil then
    // Legado (pré-1.13, rd-160052 → 1.12.2): argumentos do jogo numa
    // única string separada por espaços, sem `arguments.jvm` — o
    // driver declara o que o manifesto moderno declararia (classpath
    // o host monta; natives_directory o host substitui). Placeholders
    // antigos são normalizados para os nomes atuais.
    if plan.java_major == nil then plan.java_major = 8 end
    push(plan.jvm_args, "-Djava.library.path=${natives_directory}")
    for _, token in str.split(str.trim(ver.minecraftArguments), " ") do
      if token != "" then
        token = str.replace(token, "${auth_session}", "${auth_access_token}")
        token = str.replace(token, "${game_assets}", "${assets_root}")
        token = str.replace(token, "${user_properties}", "{}")
        push(plan.game_args, token)
      end
    end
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
