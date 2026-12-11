// Driver de init vanilla (categoria `load`, capacidade `loader`): planeja
// como o Minecraft cru inicializa — main class, argumentos de JVM/jogo de
// cada era de convenção do manifesto e o major do Java. O download do jogo
// em si é do driver `mojang` (categoria `find`); aqui só o plano de init.
// Contrato: docs/FOGO/contratos/loader.md (loader_versions + loader_plan).
//
// `mods = false`: vanilla não carrega mods (hoje). Se um dia tiver suporte
// nativo, é este arquivo que muda — a página de Conteúdo lê o meta.

function meta()
  return { id = "vanilla", name = "Vanilla (sem mods)",
           capabilities = ["loader", "network"], mods = false, default = true }
end

function fetch_json(url)
  res = http.request({ method = "GET", url = url })
  if res.status != 200 then error("HTTP " .. tostring(res.status) .. " em " .. url) end
  return json.parse(res.body)
end

function version_json(ctx)
  manifest = fetch_json("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
  for _, candidate in manifest.versions do
    if candidate.id == ctx.game_version then
      return fetch_json(candidate.url)
    end
  end
  error("versão '" .. ctx.game_version .. "' não encontrada")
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

// Placeholders legados sem substituto no host viram os nomes atuais/{}.
function normalize_token(token)
  if type(token) != "string" then return token end
  token = str.replace(token, "${user_properties}", "{}")
  return token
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

function loader_versions(ctx)
  return [{ version_id = ctx.game_version, stable = true }]
end

function loader_plan(ctx)
  ver = version_json(ctx)
  java_major = nil
  if ver.javaVersion != nil then java_major = ver.javaVersion.majorVersion end

  jvm_args = []
  game_args = []
  if ver.arguments != nil then
    if ver.arguments.jvm != nil then jvm_args = flatten_args(ver.arguments.jvm, ctx) end
    if ver.arguments.game != nil then game_args = flatten_args(ver.arguments.game, ctx) end
  elseif ver.minecraftArguments != nil then
    // Legado (pré-1.13, rd-160052 → 1.12.2): argumentos do jogo numa
    // única string separada por espaços, sem `arguments.jvm` — este
    // loader declara o que o manifesto moderno declararia:
    // -Djava.library.path=${natives_directory} (o host substitui o
    // placeholder do contrato) e normaliza placeholders antigos.
    if java_major == nil then java_major = 8 end
    push(jvm_args, "-Djava.library.path=${natives_directory}")
    for _, token in str.split(str.trim(ver.minecraftArguments), " ") do
      if token != "" then
        token = str.replace(token, "${auth_session}", "${auth_access_token}")
        token = str.replace(token, "${game_assets}", "${assets_root}")
        token = str.replace(token, "${user_properties}", "{}")
        push(game_args, token)
      end
    end
  end

  jvm_args = append_classpath_main(jvm_args, ver.mainClass)

  return {
    inherits_from = ctx.game_version,
    main_class = ver.mainClass,
    java_major = java_major,
    libraries = [],
    files = [],
    processors = [],
    args = { jvm = jvm_args, game = game_args },
    data = {},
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
