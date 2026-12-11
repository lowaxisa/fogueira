// Driver loader Fabric (meta.fabricmc.net). Contrato: docs/FOGO/contratos/loader.md.

function meta()
  return { id = "fabric", name = "Fabric Loader",
           capabilities = ["loader", "network"], mods = true }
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
      push(out, value)
    elseif type(value) == "map" then
      if rules_allow(value.rules, ctx) then
        inner = value.value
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

function flatten_maybe(args_map, key, ctx)
  if args_map == nil then return [] end
  if args_map[key] == nil then return [] end
  return flatten_args(args_map[key], ctx)
end

function mav_path(coord)
  parts = str.split(coord, ":")
  if len(parts) < 3 then return nil end
  group = str.replace(parts[0], ".", "/")
  artifact = parts[1]
  version = parts[2]
  file = artifact .. "-" .. version
  if len(parts) > 3 then file = file .. "-" .. parts[3] end
  return group .. "/" .. artifact .. "/" .. version .. "/" .. file .. ".jar"
end

function convert_libs(list, ctx)
  out = []
  if list == nil then return out end
  for _, lib in list do
    if rules_allow(lib.rules, ctx) then
      try
        item = { name = lib.name }
        artifact = nil
        if lib.downloads != nil then artifact = lib.downloads.artifact end
        if artifact != nil and artifact.url != nil and artifact.url != "" then
          item.url = artifact.url
          item.sha1 = artifact.sha1
          item.path = artifact.path
        elseif lib.url != nil and lib.url != "" then
          path = mav_path(lib.name)
          if path != nil then
            base = lib.url
            tail = str.split(base, "")
            if tail[len(tail) - 1] != "/" then base = base .. "/" end
            item.url = base .. path
            item.sha1 = lib.sha1
            item.path = path
          end
        end
        if item.url != nil then push(out, item) end
      except err
        log.info("lib ignorada: " .. tostring(lib.name) .. " (" .. err .. ")")
      end
    end
  end
  return out
end

function loader_versions(ctx)
  // Por versão do jogo (só loaders compatíveis), não a lista global.
  // O endpoint por-jogo aninha: [{loader={version,stable,...}, ...}];
  // o global é plano [{version,stable}] — aceitamos os dois.
  url = "https://meta.fabricmc.net/v2/versions/loader"
  if ctx.game_version != nil then url = url .. "/" .. ctx.game_version end
  data = fetch_json(url)
  out = []
  for _, entry in data do
    loader = entry.loader
    if loader != nil then
      push(out, { version_id = loader.version, stable = loader.stable })
    elseif entry.version != nil then
      push(out, { version_id = entry.version, stable = entry.stable })
    end
  end
  return out
end

function loader_plan(ctx)
  url = "https://meta.fabricmc.net/v2/versions/loader/"
    .. ctx.game_version .. "/" .. ctx.loader_version .. "/profile/json"
  profile = fetch_json(url)
  return {
    inherits_from = ctx.game_version,
    main_class = profile.mainClass,
    libraries = convert_libs(profile.libraries, ctx),
    files = [],
    processors = [],
    args = {
      jvm = append_classpath_main(flatten_maybe(profile.arguments, "jvm", ctx), profile.mainClass),
      game = flatten_maybe(profile.arguments, "game", ctx),
    },
    data = {},
  }
end

// O trio `-cp ${classpath} <main>` fecha os args JVM do loader: tira
// qualquer par `-cp`/placeholder que o perfil já traga e declara o
// trio no fim (o host só substitui `${classpath}` e anexa os game args).
function append_classpath_main(jvm_args, main_class)
  out = []
  skip = false
  for _, a in jvm_args do
    if skip then
      skip = false
    elseif a == "-cp" then
      skip = true
    elseif a != "${classpath}" and a != main_class then
      push(out, a)
    end
  end
  push(out, "-cp")
  push(out, "${classpath}")
  push(out, main_class)
  return out
end

function content_paths(ctx)
  return { mod = "mods", resourcepack = "resourcepacks",
           shader = "shaderpacks", datapack = "datapacks" }
end
