// Libzinha de helpers da categoria `root`: funções exportadas pro
// registro pra qualquer driver poder reaproveitar via
// core.register_call("utils", "<função>", [args]) sem repetir código.
// Não roda no boot nem é serviço — só biblioteca. Função exposta recebe
// call_filepath/call_fileregister do chamador antes dos argumentos.

core.allow_register_call_functions(["probe", "stem_of", "slug"])

function meta()
  return { id = "utils", name = "Utils (root)",
           capabilities = ["root"] }
end

// Diagnóstico: quem chamou, de onde.
function probe(call_filepath, call_fileregister)
  return "root:" .. call_fileregister .. "@" .. call_filepath
end

// Nome do arquivo sem o último sufixo ("pt.br.json" -> "pt.br").
function stem_of(call_filepath, call_fileregister, name)
  parts = str.split(name, ".")
  stem = ""
  for i, part in parts do
    if i < len(parts) - 1 then
      if i > 0 then stem = stem .. "." end
      stem = stem .. part
    end
  end
  return stem
end

// Slug de nome de pasta: minúsculas, pontuação/espaço viram `-`,
// colapsa e apara `-`. Vazio vira "instance".
function slug(call_filepath, call_fileregister, name)
  s = str.lower(name)
  for _, ch in str.split(" .,;:!?@#$%^&*()[]{}<>|/\\\"'_+=~`", "") do
    s = str.replace(s, ch, "-")
  end
  parts = str.split(s, "-")
  out = ""
  for _, part in parts do
    if part != "" then
      if out != "" then out = out .. "-" end
      out = out .. part
    end
  end
  if out == "" then return "instance" end
  return out
end
