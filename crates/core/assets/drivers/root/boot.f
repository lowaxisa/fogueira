// Serviço de boot (categoria `root`, meta `start_on_boot = true`): o
// núcleo chama `start_on_boot(ctx)` em TODO boot, depois de semear
// drivers/idiomas novos. ctx.root = raiz de dados (string).
//
// Migração de formato: JSONs de idioma antigos (sem bloco `meta`)
// ganham o meta abaixo, preservando todos os textos. A REGRA mora aqui
// (driver .f), nunca no núcleo — migração nova = outro `start_on_boot`
// em `drivers/root/` (ou rotina periódica se não for coisa de boot).

function meta()
  return { id = "migrations", name = "Migrations (root)",
           capabilities = ["root", "register"], start_on_boot = true }
end

function metas()
  out = {
    english = { id = "english", name = "English", default = true,
                aliases = ["en", "en-us"] },
    spanish = { id = "spanish", name = "Español",
                aliases = ["es", "espanol", "español"] },
    german = { id = "german", name = "Deutsch",
               aliases = ["de", "deutsch"] },
    french = { id = "french", name = "Français",
               aliases = ["fr", "francais", "français"] },
    russian = { id = "russian", name = "Русский", aliases = ["ru"] },
    japanese = { id = "japanese", name = "日本語", aliases = ["ja"] },
    arabic = { id = "arabic", name = "العربية", aliases = ["ar"] },
  }
  out["portuguese-brazil"] = { id = "portuguese-brazil",
                name = "Português (Brasil)",
                aliases = ["portuguese", "pt", "pt-br"] }
  out["chinese-simplified"] = { id = "chinese-simplified",
                name = "中文 (简体)",
                aliases = ["chinese", "simplified-chinese", "zh",
                           "zh-cn", "zh-hans"] }
  return out
end

function start_on_boot(ctx)
  by_stem = metas()
  for _, name in fs.list("languages") do
    // Isolamento por arquivo: um JSON corrompido não bloqueia os demais.
    try
      parts = str.split(name, ".")
      if len(parts) >= 2 and str.lower(parts[len(parts) - 1]) == "json" then
        // Stem via lib do root (utils.f); fallback inline se sumir.
        stem = ""
        try
          stem = register.function_call("utils", "stem_of", [name])
        except err2
          for i, part in parts do
            if i < len(parts) - 1 then
              if i > 0 then stem = stem .. "." end
              stem = stem .. part
            end
          end
        end
        text = fs.read("languages/" .. name)
        data = json.parse(text)
        if type(data) == "map" and data.meta == nil then
          inject = by_stem[stem]
          if inject == nil then
            // Casa por id ou apelido normalizado (en.json, pt-br.json, ...).
            wanted = str.replace(str.lower(stem), "_", "-")
            for _, candidate in by_stem do
              if candidate.id == wanted then inject = candidate end
              if candidate.aliases != nil then
                for _, alias in candidate.aliases do
                  if alias == wanted then inject = candidate end
                end
              end
            end
          end
          if inject == nil then
            inject = { id = str.replace(str.lower(stem), "_", "-"),
                       name = stem }
          end
          data.meta = inject
          // Escrita atômica: temp (sem sufixo .json) + rename por cima.
          tmp = "languages/" .. name .. ".fogueira-tmp"
          fs.write(tmp, json.encode_pretty(data) .. "\n")
          fs.rename(tmp, "languages/" .. name)
          log.info("rotina migrations: meta injetado em languages/" .. name)
        end
      end
    except err
      log.info("rotina migrations: pulando languages/" .. name .. " (" .. err .. ")")
    end
  end
  // Isolamento por fase: falha numa migração não impede a outra.
  try
    migrate_instances()
  except err
    log.info("rotina migrations: pulando migrate_instances (" .. err .. ")")
  end
  try
    migrate_legacy_settings()
  except err
    log.info("rotina migrations: pulando migrate_legacy_settings (" .. err .. ")")
  end
  return nil
end

// Migração da configuração legada: o `settings.json` da raiz (de antes
// das configurações por usuário) vira o do usuário ativo e sai da
// raiz — nunca vaza para as contas seguintes. Sem usuário ativo, o
// legado fica (é o que a GUI lê até existir conta). Idempotente e
// isolada: accounts.json corrompido só pula esta migração.
function migrate_legacy_settings()
  if not fs.exists("settings.json") then return nil end
  try
    data = json.parse(fs.read("accounts.json"))
    active = data.active
    if type(active) == "string" and active != "" then
      own = "users/" .. active .. "/settings.json"
      if not fs.exists(own) then
        fs.write(own, fs.read("settings.json"))
        log.info("rotina migrations: settings legado migrado para " .. own)
      end
      fs.remove("settings.json")
    end
  except err
    log.info("rotina migrations: pulando settings legado (" .. err .. ")")
  end
  return nil
end

// Migração de layout de instâncias: de
// `users/<dono>/instances/<uuid>/minecraft/` (game dir aninhado) para
// `instances/<nome>/` (a pasta já é o game dir; `folder` gravado no
// instance.json). Idempotente: depois de migrar, a origem some.
function migrate_instances()
  if not fs.exists("users") then return nil end
  for _, owner_name in fs.list("users") do
    // Isolamento por dono: um dono ilegível (`fs.list` da base) pula
    // só ele — os demais donos continuam neste boot.
    try
      base = "users/" .. owner_name .. "/instances"
      if fs.exists(base) then
        for _, uuid_name in fs.list(base) do
          try
            src_dir = base .. "/" .. uuid_name
            data = json.parse(fs.read(src_dir .. "/instance.json"))
            if type(data) == "map" then
              folder = nil
              try
                folder = register.function_call("utils", "slug", [tostring(data.name)])
              except err3
                folder = str.replace(str.lower(tostring(data.name)), " ", "-")
              end
              dest = "instances/" .. folder
              if fs.exists(dest) then
                // Nome ocupado: não embute sufixo — pula e deixa pro usuário.
                log.info("rotina migrations: já existe instância em " .. dest .. ", pulando " .. src_dir)
              else
                fs.mkdir(dest)
                game_src = src_dir .. "/minecraft"
                if fs.exists(game_src) then
                  for _, entry in fs.list(game_src) do
                    fs.rename(game_src .. "/" .. entry, dest .. "/" .. entry)
                  end
                end
                data.folder = folder
                fs.write(dest .. "/instance.json", json.encode_pretty(data) .. "\n")
                fs.remove(src_dir)
                log.info("rotina migrations: instância migrada para " .. dest)
              end
            end
          except err2
            log.info("rotina migrations: pulando instância " .. base .. "/" .. uuid_name .. " (" .. err2 .. ")")
          end
        end
      end
    except err
      log.info("rotina migrations: pulando dono " .. owner_name .. " (" .. err .. ")")
    end
  end
  return nil
end
