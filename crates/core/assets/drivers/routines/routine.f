// Rotina periódica (categoria `routines`): o núcleo chama `routine(ctx)`
// a cada `interval_ms` (declarado no meta() abaixo), para sempre,
// enquanto o app roda. Modelo vazio para rotinas do usuário — edite à
// vontade (ou crie outro .f em drivers/routines/ com routine(ctx)).

core.allow_register_call_functions(["ping"])

// Exposta ao registro: qualquer driver (inclusive esta rotina) chama via
// core.register_call("example-routine", "ping", []) e recebe o retorno.
// Os dois primeiros argumentos são sempre call_filepath/call_fileregister
// (caminho e registro de quem chamou).
function ping(call_filepath, call_fileregister)
  return "pong"
end

function meta()
  return { id = "example-routine", name = "Exemplo de rotina",
           capabilities = ["routines"], interval_ms = 30000 }
end

function routine(ctx)
  return nil
end
