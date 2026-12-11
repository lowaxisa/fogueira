// Rotina periódica (categoria `root`, meta `is_routine = true`): o
// núcleo chama `routine(ctx)` a cada `routine_sleep_time` ms (meta
// abaixo), para sempre, enquanto o app roda. Modelo vazio para
// rotinas do usuário — edite à vontade (ou crie outro .f em
// drivers/root/ com is_routine no meta).

register.function_export(["ping"])

// Exportada ao registro (capacidade `register` no meta): qualquer
// módulo com `register` chama via
// register.function_call("example-routine", "ping", []) e recebe o
// retorno. Os dois primeiros argumentos são sempre
// call_filepath/call_fileregister (caminho e registro de quem chamou).
function ping(call_filepath, call_fileregister)
  return "pong"
end

function meta()
  return { id = "example-routine", name = "Exemplo de rotina",
           capabilities = ["root", "register"], is_routine = true,
           routine_sleep_time = 30000 }
end

function routine(ctx)
  return nil
end
