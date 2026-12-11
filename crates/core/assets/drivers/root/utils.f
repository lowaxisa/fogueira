// Libzinha de helpers da categoria `root`: funções exportadas pro
// registro pra qualquer driver poder reaproveitar via
// core.register_call("utils", "<função>", [args]) sem repetir código.
// Não roda no boot nem é serviço — só biblioteca. Função exposta recebe
// call_filepath/call_fileregister do chamador antes dos argumentos.

core.allow_register_call_functions(["probe", "stem_of"])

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
