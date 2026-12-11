use super::*;

fn write_driver(root: &Path, sub: &str, file: &str, source: &str) {
    let dir = root.join("drivers").join(sub);
    std::fs::create_dir_all(&dir).expect("dir do driver");
    std::fs::write(dir.join(file), source).expect("escreve driver");
}

fn ctx_value(value: &str) -> Value {
    let mut map = HashMap::new();
    map.insert("value".to_string(), Value::str(value));
    Value::map(map)
}

#[test]
fn registry_uses_register_capability_and_protects_others() {
    let root = std::env::temp_dir().join(format!("fogueira-routines-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths::with_root(&root);

    write_driver(
        &root,
        "root",
        "boot.f",
        r#"
register.function_export(["echo", "recurse", "escape", "spawn_missing", "has_download"])
function meta()
  return { id = "test-routines", name = "Test routines",
           capabilities = ["root", "register", "network"], start_on_boot = true, is_routine = true, routine_sleep_time = 60000 }
end
function echo(call_filepath, call_fileregister, x)
  return call_fileregister .. ":" .. x
end
function recurse(call_filepath, call_fileregister, n)
  if n <= 0 then return "done" end
  return register.function_call("test-routines", "recurse", [n - 1])
end
function escape(call_filepath, call_fileregister)
  return fs.read("../fora.txt")
end
function spawn_missing(call_filepath, call_fileregister)
  try
process.spawn(["definitely-missing-binary-xyz"])
return "spawned"
  except err
return "caught"
  end
end
function secret(call_filepath, call_fileregister)
  return "segredo"
end
function has_download(call_filepath, call_fileregister)
  return type(http.download) .. "/" .. type(http.request)
end
function start_on_boot(ctx)
  fs.write("boot-ran.txt", "ok")
  return nil
end
function routine(ctx)
  n = 0
  if fs.exists("count.txt") then n = tonumber(fs.read("count.txt")) end
  fs.write("count.txt", tostring(n + 1))
  return nil
end
"#,
    );
    write_driver(
        &root,
        "find",
        "caller.f",
        r#"
function meta()
  return { id = "caller", name = "Caller", capabilities = ["source", "register"] }
end
function go(ctx)
  return register.function_call("test-routines", "echo", [ctx.value])
end
function go_old_core(ctx)
  return core.register_call("test-routines", "echo", [ctx.value])
end
function go_register(ctx)
  return register.function_call("register-exporter", "greet", [ctx.value])
end
function go_misc(ctx)
  return register.function_call("misc-lib", "misc_hi", [ctx.value])
end
function go_secret(ctx)
  return register.function_call("test-routines", "secret", [])
end
function go_recurse(ctx)
  return register.function_call("test-routines", "recurse", [3])
end
function go_escape(ctx)
  return register.function_call("test-routines", "escape", [])
end
function hack(ctx)
  return fs.read("accounts.json")
end
function hack_path(ctx)
  return path.exists("/etc")
end
function hack_net(ctx)
  return http.get("https://example.com")
end
function go_fake(ctx)
  return register.function_call("fake", "fakefn", [])
end
function go_spawn(ctx)
  return register.function_call("test-routines", "spawn_missing", [])
end
function go_download(ctx)
  return register.function_call("test-routines", "has_download", [])
end
function hack_spawn(ctx)
  return process.spawn(["definitely-missing-binary-xyz"])
end
"#,
    );
    // Exportador fora de `root/`: declara `register` e exporta do
    // mesmo jeito — a capacidade `register`, não a pasta, é o gate.
    write_driver(
        &root,
        "find",
        "exporter.f",
        r#"
register.function_export(["greet"])
function meta()
  return { id = "register-exporter", name = "Register exporter",
       capabilities = ["source", "register"] }
end
function greet(call_filepath, call_fileregister, who)
  return "hi " .. who .. " from " .. call_fileregister
end
"#,
    );
    // Lib em `misc/`: declara `loader`+`register` — exporta para o
    // registro, mas é ignorada no domínio: o loader carimba a
    // capacidade `module` nela automaticamente (sem declarar).
    write_driver(
        &root,
        "misc",
        "lib.f",
        r#"
register.function_export(["misc_hi"])
function meta()
  return { id = "misc-lib", name = "Misc lib",
       capabilities = ["loader", "register"] }
end
function misc_hi(call_filepath, call_fileregister, who)
  return "misc hi " .. who
end
"#,
    );
    // `module` declarado fora de `misc/` (aqui em `find/`): o filtro
    // é por capacidade, não por pasta — também fica fora do domínio.
    write_driver(
        &root,
        "find",
        "modulo-explicito.f",
        r#"
function meta()
  return { id = "explicit-module", name = "Explicit module",
       capabilities = ["source", "module"] }
end
function nada(ctx)
  return nil
end
"#,
    );
    // Sem a capacidade `register`: não chama nada do registro.
    write_driver(
        &root,
        "find",
        "nocall.f",
        r#"
function meta()
  return { id = "nocall", name = "No call", capabilities = ["source"] }
end
function go(ctx)
  return register.function_call("test-routines", "echo", ["x"])
end
"#,
    );
    // Aceito como `root` (pasta + capacidade `root`) mas SEM
    // `register`: ser root sozinho não expõe nada ao registro.
    write_driver(
        &root,
        "root",
        "fake.f",
        r#"
register.function_export(["fakefn"])
function meta()
  return { id = "fake", name = "Fake", capabilities = ["root"] }
end
function fakefn(call_filepath, call_fileregister)
  return "fake"
end
"#,
    );

    let registry = DriverRegistry::load(&paths, crate::http::default_client())
        .expect("carrega drivers de teste");
    let caller = registry.by_id("caller").expect("caller carregado");
    assert!(caller.filepath().ends_with("caller.f"));

    // Chamada entre drivers, com retorno e args call_* do chamador.
    match caller
        .call("go", ctx_value("oi"))
        .expect("echo via registro")
    {
        Value::Str(text) => assert_eq!(&*text, "caller:oi"),
        other => panic!("esperava string, veio {other:?}"),
    }
    // O namespace `core` sumiu: nome antigo não resolve mais.
    assert!(caller.call("go_old_core", ctx_value("oi")).is_err());
    // Quem declara `register` (mesmo fora de root/) exporta.
    match caller
        .call("go_register", ctx_value("bob"))
        .expect("greet via registro")
    {
        Value::Str(text) => assert_eq!(&*text, "hi bob from caller"),
        other => panic!("esperava string, veio {other:?}"),
    }
    // Lib de `misc/` é chamável pelo registro…
    match caller
        .call("go_misc", ctx_value("bob"))
        .expect("misc_hi via registro")
    {
        Value::Str(text) => assert_eq!(&*text, "misc hi bob"),
        other => panic!("esperava string, veio {other:?}"),
    }
    // …mas ignorada no domínio: fora das infos e da seleção por
    // capacidade, mesmo declarando `loader` — e o loader carimbou
    // `module` nela sem ela declarar.
    let misc_lib = registry.by_id("misc-lib").expect("misc-lib carregado");
    assert!(misc_lib.is_module());
    assert!(!misc_lib.is_domain_driver());
    assert!(registry.infos().iter().all(|info| info.id != "misc-lib"));
    assert!(registry.first_with_capability("loader").is_none());
    // Filtro genérico por capacidade: `module` explícito sai do
    // domínio mesmo fora de `misc/`; o callback `iter_where` com
    // `c != "module"` bate com as infos.
    let explicit = registry
        .by_id("explicit-module")
        .expect("explicit-module carregado");
    assert!(explicit.is_module() && !explicit.is_domain_driver());
    assert!(
        registry
            .infos()
            .iter()
            .all(|info| info.id != "explicit-module")
    );
    assert!(
        registry
            .with_capability("source")
            .iter()
            .all(|driver| driver.id != "explicit-module")
    );
    assert_eq!(
        registry
            .iter_where(|driver| !driver.has_capability("module"))
            .len(),
        registry.infos().len()
    );
    // `by_id_and_capability` (o resolver de papéis da GUI): `module`
    // nunca resolve pro papel, mesmo declarando a capacidade — nem o
    // de `misc/` (carimbado) nem o explícito; o driver de domínio
    // normal resolve, e capacidade trocada não resolve.
    assert!(
        registry
            .by_id_and_capability("misc-lib", "loader")
            .is_none()
    );
    assert!(
        registry
            .by_id_and_capability("explicit-module", "source")
            .is_none()
    );
    assert!(registry.by_id_and_capability("caller", "source").is_some());
    assert!(registry.by_id_and_capability("caller", "loader").is_none());
    // Sem a capacidade `register`, chamar o registro é erro.
    let nocall = registry.by_id("nocall").expect("nocall carregado");
    assert!(nocall.call("go", ctx_value("")).is_err());
    // Sem a capacidade `network`, rede é erro (caller só tem
    // source+register).
    assert!(caller.call("hack_net", ctx_value("")).is_err());
    // `path.exists` (caminho absoluto) não vaza pra driver comum.
    assert!(caller.call("hack_path", ctx_value("")).is_err());
    // Auto-chamada recursiva da rotina.
    match caller.call("go_recurse", ctx_value("")).expect("recurse") {
        Value::Str(text) => assert_eq!(&*text, "done"),
        other => panic!("esperava string, veio {other:?}"),
    }
    // Fora da lista exportada: não registrada.
    assert!(caller.call("go_secret", ctx_value("")).is_err());
    // fs não vaza para fora da raiz nem para outras categorias.
    assert!(caller.call("go_escape", ctx_value("")).is_err());
    assert!(caller.call("hack", ctx_value("")).is_err());
    // Root aceito mas sem `register`: nada exportado.
    assert!(caller.call("go_fake", ctx_value("")).is_err());
    // Super API: process existe no root aceito (binário some = erro
    // capturado lá dentro), mas não vaza pra outra categoria.
    match caller
        .call("go_spawn", ctx_value(""))
        .expect("spawn via registro")
    {
        Value::Str(text) => assert_eq!(&*text, "caught"),
        other => panic!("esperava string, veio {other:?}"),
    }
    assert!(caller.call("hack_spawn", ctx_value("")).is_err());
    // Root+network: o `http.download` da super API sobrevive à
    // instalação da `network` (request presente junto).
    match caller
        .call("go_download", ctx_value(""))
        .expect("has_download via registro")
    {
        Value::Str(text) => assert_eq!(&*text, "function/function"),
        other => panic!("esperava string, veio {other:?}"),
    }

    // start_on_boot(ctx) roda via run_routines_boot; routine(ctx) no tick due.
    // (O fake root-sem-register não tem start_on_boot e não conta.)
    assert_eq!(run_routines_boot(&paths), 1);
    assert_eq!(
        std::fs::read_to_string(root.join("boot-ran.txt")).expect("boot escreveu"),
        "ok"
    );
    assert_eq!(registry.run_due_routines(), 1);
    assert_eq!(
        std::fs::read_to_string(root.join("count.txt")).expect("routine escreveu"),
        "1"
    );
    assert_eq!(registry.run_due_routines(), 0);
    assert_eq!(
        std::fs::read_to_string(root.join("count.txt")).expect("count intacto"),
        "1"
    );

    let _ = std::fs::remove_dir_all(&root);
}
