// Serviço de background (categoria `routines`): o núcleo chama
// `boot(ctx)` em TODO boot, depois de semear drivers/idiomas novos.
// Contrato: docs/FOGO.md (rotinas). ctx.root = raiz de dados (string).
//
// Migração de formato: JSONs de idioma antigos (sem bloco `meta`)
// ganham o meta abaixo, preservando todos os textos. A REGRA mora aqui
// (driver .f), nunca no núcleo — migração nova = rotina nova neste
// arquivo (ou em outro .f de `routines/` com `boot(ctx)`).

core.allow_register_call_functions(["probe"])

// Função exposta ao registro (qualquer driver pode chamar via
// core.register_call("migrations", "probe", []); recebe
// call_filepath/call_fileregister do chamador antes dos argumentos).
function probe(call_filepath, call_fileregister)
  return "boot:" .. call_fileregister .. "@" .. call_filepath
end

function meta()
  return { id = "migrations", name = "Migrations (rotinas de sistema)",
           capabilities = ["routines"] }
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

function boot(ctx)
  by_stem = metas()
  for _, name in fs.list("languages") do
    // Isolamento por arquivo: um JSON corrompido não bloqueia os demais.
    try
      parts = str.split(name, ".")
      if len(parts) >= 2 and str.lower(parts[len(parts) - 1]) == "json" then
        stem = ""
        for i, part in parts do
          if i < len(parts) - 1 then
            if i > 0 then stem = stem .. "." end
            stem = stem .. part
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
  return nil
end
