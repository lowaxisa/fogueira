// Driver loader NeoForge (maven.neoforged.net). Contrato: docs/FOGO/contratos/loader.md.

function meta()
  return { id = "neoforge", name = "NeoForge",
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
        else
          // URL vazia/ausente: deriva do Maven.
          path = mav_path(lib.name)
          if path != nil then
            item.url = maven_url(path, lib.name)
            item.path = path
            if artifact != nil then
              item.sha1 = artifact.sha1
              if artifact.path != nil then item.path = artifact.path end
            end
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

function coord_path(coord, ext)
  parts = str.split(coord, ":")
  if len(parts) < 3 then return nil end
  group = str.replace(parts[0], ".", "/")
  file = parts[1] .. "-" .. parts[2]
  if len(parts) > 3 then file = file .. "-" .. parts[3] end
  return group .. "/" .. parts[1] .. "/" .. parts[2] .. "/" .. file .. "." .. ext
end

// "[g:a:v[:classificador]@ext]" -> { path = caminho Maven, coord = ... }
function bracket_file(value)
  if type(value) != "string" then return nil end
  if not str.starts_with(value, "[") then return nil end
  inner = str.split(str.split(value, "]")[0], "[")[1]
  if inner == nil then return nil end
  coord = inner
  ext = "jar"
  at_parts = str.split(inner, "@")
  if len(at_parts) > 1 then
    coord = at_parts[0]
    ext = at_parts[1]
  end
  path = coord_path(coord, ext)
  if path == nil then return nil end
  return { path = path, coord = coord }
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
  // Esquemas: MC 1.20.1-1.25.x -> prefixo "major.minor." do MC sem o
  // primeiro componente (1.21.1 -> 21.1.x); MC 26.x -> versão cheia
  // (26.1.2 -> 26.1.2.x, inclusive ids de 2 partes: 26.1 -> 26.1.x).
  parts = str.split(ctx.game_version, ".")
  major = tonumber(parts[0])
  prefix = nil
  if len(parts) >= 3 then
    if major != nil and major >= 26 then
      prefix = ctx.game_version .. "."
    else
      prefix = parts[1] .. "." .. parts[2] .. "."
    end
  elseif len(parts) == 2 and major != nil and major >= 26 then
    prefix = ctx.game_version .. "."
  end
  if prefix == nil then return [] end
  out = []
  for _, chunk in str.split(res.body, "<version>") do
    version = str.trim(str.split(chunk, "</version>")[0])
    if str.starts_with(version, prefix) then
      push(out, { version_id = version,
                  stable = not str.contains(version, "-") })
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
      if main_path != nil then
        push(files, { url = maven_url(main_path, proc.jar), path = main_path })
        classpath = []
        if proc.classpath != nil then
          for _, coord in proc.classpath do
            path = mav_path(coord)
            if path != nil then
              push(classpath, path)
              push(files, { url = maven_url(path, coord), path = path })
            end
          end
        end
        sides = []
        if proc.sides != nil then sides = proc.sides end
        pargs = []
        if proc.args != nil then
          for _, a in proc.args do
            if type(a) == "string" then
              // Tokens que o host sabe substituir ({minecraft}) ou o lado fixo.
              a = str.replace(a, "{MINECRAFT_JAR}", "{minecraft}")
              a = str.replace(a, "{SIDE}", "client")
              push(pargs, a)
            end
          end
        end
        push(processors, {
          main = main_path,
          classpath = classpath,
          args = pargs,
          sides = sides,
          outputs = output_keys(proc.outputs),
        })
      end
    end
  end

  data = {}
  if profile.data != nil then
    for _, key in keys(profile.data) do
      value = profile.data[key]
      spec = nil
      if type(value) == "map" then
        spec = value.client
      elseif type(value) == "string" then
        spec = value
      end
      if spec != nil then
        bf = bracket_file(spec)
        if bf != nil then
          // Coordenada entre colchetes vira arquivo Maven baixável.
          push(files, { url = maven_url(bf.path, bf.coord), path = bf.path })
          data[key] = bf.path
        else
          data[key] = spec
        end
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
      jvm = append_classpath_main(flatten_maybe(ver.arguments, "jvm", ctx), ver.mainClass),
      game = flatten_maybe(ver.arguments, "game", ctx),
    },
    data = data,
  }
end

// O trio `-cp ${classpath} <main>` fecha os args JVM do loader: tira
// qualquer par `-cp`/placeholder que o manifesto já traga e declara o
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
