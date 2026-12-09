// Driver loader NeoForge (maven.neoforged.net). Contrato: docs/FOGO.md §6.3.

function meta()
  return { api = 1, id = "neoforge", name = "NeoForge",
           capabilities = ["loader"] }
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

function convert_libs(list, ctx)
  out = []
  if list == nil then return out end
  for _, lib in list do
    if rules_allow(lib.rules, ctx) then
      item = { name = lib.name }
      if lib.downloads != nil and lib.downloads.artifact != nil then
        artifact = lib.downloads.artifact
        item.url = artifact.url
        item.sha1 = artifact.sha1
        item.path = artifact.path
      end
      push(out, item)
    end
  end
  return out
end

function mav_path(coord)
  parts = str.split(coord, ":")
  group = str.replace(parts[0], ".", "/")
  artifact = parts[1]
  version = parts[2]
  file = artifact .. "-" .. version
  if len(parts) > 3 then file = file .. "-" .. parts[3] end
  return group .. "/" .. artifact .. "/" .. version .. "/" .. file .. ".jar"
end

function maven_url(path, coord)
  if str.starts_with(coord, "net.neoforged") then
    return "https://maven.neoforged.net/releases/" .. path
  end
  if str.starts_with(coord, "net.minecraftforge") then
    return "https://maven.minecraftforge.net/" .. path
  end
  return "https://repo1.maven.org/maven2/" .. path
end

function output_keys(outputs)
  out = []
  if outputs == nil then return out end
  for _, key in keys(outputs) do
    push(out, key)
  end
  return out
end

function loader_versions(ctx)
  res = http.request({
    method = "GET",
    url = "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml",
  })
  if res.status != 200 then error("HTTP " .. tostring(res.status)) end
  // NeoForge usa esquema "major.minor.patch" a partir do MC (1.21.1 -> 21.1.x)
  parts = str.split(ctx.game_version, ".")
  prefix = parts[1] .. "." .. parts[2] .. "."
  out = []
  for _, chunk in str.split(res.body, "<version>") do
    version = str.trim(str.split(chunk, "</version>")[0])
    if str.starts_with(version, prefix) then
      push(out, { version_id = version, stable = true })
    end
  end
  return out
end

function loader_plan(ctx)
  fv = ctx.loader_version
  base = "https://maven.neoforged.net/releases/net/neoforged/neoforge/" .. fv .. "/"
  installer = base .. "neoforge-" .. fv .. "-installer.jar"
  profile = archive.json_at(installer, "install_profile.json")
  ver = archive.json_at(installer, "version.json")

  files = []
  processors = []
  if profile.processors != nil then
    for _, proc in profile.processors do
      main_path = mav_path(proc.jar)
      push(files, { url = maven_url(main_path, proc.jar), path = main_path })
      classpath = []
      if proc.classpath != nil then
        for _, coord in proc.classpath do
          path = mav_path(coord)
          push(classpath, path)
          push(files, { url = maven_url(path, coord), path = path })
        end
      end
      sides = []
      if proc.sides != nil then sides = proc.sides end
      pargs = []
      if proc.args != nil then pargs = proc.args end
      push(processors, {
        main = main_path,
        classpath = classpath,
        args = pargs,
        sides = sides,
        outputs = output_keys(proc.outputs),
      })
    end
  end

  data = {}
  if profile.data != nil then
    for _, key in keys(profile.data) do
      value = profile.data[key]
      if type(value) == "map" then
        if value.client != nil then data[key] = value.client end
      elseif type(value) == "string" then
        data[key] = value
      end
    end
  end

  return {
    inherits_from = ctx.game_version,
    main_class = ver.mainClass,
    libraries = convert_libs(ver.libraries, ctx),
    files = files,
    processors = processors,
    args = {
      jvm = flatten_maybe(ver.arguments, "jvm", ctx),
      game = flatten_maybe(ver.arguments, "game", ctx),
    },
    data = data,
  }
end

function content_paths(ctx)
  return { mod = "mods", resourcepack = "resourcepacks",
           shader = "shaderpacks", datapack = "datapacks" }
end

function loader_dep_id(ctx)
  return "neoforge"
end
