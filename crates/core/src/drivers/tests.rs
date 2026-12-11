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
fn registry_uses_builtin_register_and_capability_namespaces() {
    let root = std::env::temp_dir().join(format!("fogueira-routines-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let paths = Paths::with_root(&root);

    write_driver(
        &root,
        "root",
        "boot.f",
        r#"
function_export(["echo", "recurse", "escape", "spawn_missing", "has_download", "fs_write_root", "has_path"])
function meta()
  return { id = "test-routines", name = "Test routines",
           capabilities = ["root", "runtime", "network"], start_on_boot = true, is_routine = true, routine_sleep_time = 60000 }
end
function echo(call_filepath, call_fileregister, x)
  return call_fileregister .. ":" .. x
end
function recurse(call_filepath, call_fileregister, n)
  if n <= 0 then return "done" end
  return function_call("test-routines", "recurse", [n - 1])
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
function fs_write_root(call_filepath, call_fileregister)
  fs.write("combo.txt", "ok")
  return "wrote"
end
function has_path(call_filepath, call_fileregister)
  return type(path.exists)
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
  return { id = "caller", name = "Caller", capabilities = ["source"] }
end
function go(ctx)
  return function_call("test-routines", "echo", [ctx.value])
end
function go_old_core(ctx)
  return core.register_call("test-routines", "echo", [ctx.value])
end
function go_register(ctx)
  return function_call("register-exporter", "greet", [ctx.value])
end
function go_misc(ctx)
  return function_call("misc-lib", "misc_hi", [ctx.value])
end
function go_secret(ctx)
  return function_call("test-routines", "secret", [])
end
function go_recurse(ctx)
  return function_call("test-routines", "recurse", [3])
end
function go_escape(ctx)
  return function_call("test-routines", "escape", [])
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
  return function_call("fake", "fakefn", [])
end
function go_spawn(ctx)
  return function_call("test-routines", "spawn_missing", [])
end
function go_download(ctx)
  return function_call("test-routines", "has_download", [])
end
function go_combo(ctx)
  return function_call("test-routines", "fs_write_root", [])
end
function go_combo_path(ctx)
  return function_call("test-routines", "has_path", [])
end
function hack_spawn(ctx)
  return process.spawn(["definitely-missing-binary-xyz"])
end
"#,
    );
    // Exportador fora de `root/`: exporta do mesmo jeito —
    // `function_export` é builtin direto, sem capacidade nenhuma.
    write_driver(
        &root,
        "find",
        "exporter.f",
        r#"
function_export(["greet"])
function meta()
  return { id = "register-exporter", name = "Register exporter",
       capabilities = ["source"] }
end
function greet(call_filepath, call_fileregister, who)
  return "hi " .. who .. " from " .. call_fileregister
end
"#,
    );
    // Lib em `misc/`: declara `loader` — exporta para o registro
    // pelo builtin `function_export`, mas é ignorada no domínio:
    // o loader carimba a capacidade `module` nela (sem declarar).
    write_driver(
        &root,
        "misc",
        "lib.f",
        r#"
function_export(["misc_hi"])
function meta()
  return { id = "misc-lib", name = "Misc lib",
       capabilities = ["loader"] }
end
function misc_hi(call_filepath, call_fileregister, who)
  return "misc hi " .. who
end
"#,
    );
    // `module` declarado fora de `misc/` (aqui em `find/`): o filtro
    // é por capacidade, não por pasta — também fica fora do domínio.
    // E `runtime`+`module` não ganha a visão de `java/` (o resolver
    // exige `runtime` sem `module`): `fs` nem é instalado.
    write_driver(
        &root,
        "find",
        "modulo-explicito.f",
        r#"
function meta()
  return { id = "explicit-module", name = "Explicit module",
       capabilities = ["source", "module", "runtime"] }
end
function nada(ctx)
  return nil
end
function probe_fs(ctx)
  return fs.exists("java")
end
"#,
    );
    // Sem capacidade nenhuma além do papel: o registro é builtin
    // direto — chama função exportada do mesmo jeito.
    write_driver(
        &root,
        "find",
        "plain.f",
        r#"
function meta()
  return { id = "plain", name = "Plain", capabilities = ["source"] }
end
function go(ctx)
  return function_call("test-routines", "echo", ["x"])
end
"#,
    );
    // Aceito como `root` (pasta + capacidade `root`): exporta pelo
    // builtin — ser root não é pré-requisito nem impedimento.
    write_driver(
        &root,
        "root",
        "fake.f",
        r#"
function_export(["fakefn"])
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
    // Exportador fora de `root/` exporta pelo builtin.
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
    // Sem capacidade de registro (ela nem existe mais): chamar o
    // registro é builtin direto — funciona sem declarar nada.
    let plain = registry.by_id("plain").expect("plain carregado");
    match plain.call("go", ctx_value("")).expect("echo pelo builtin") {
        Value::Str(text) => assert_eq!(&*text, "plain:x"),
        other => panic!("esperava string, veio {other:?}"),
    }
    // `runtime`+`module`: sem `fs` (a visão de `java/` exige
    // `runtime` sem `module`).
    assert!(explicit.call("probe_fs", ctx_value("")).is_err());
    // Sem a capacidade `network`, rede é erro (caller só tem
    // source).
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
    // Root aceito exporta pelo builtin, como qualquer driver.
    match caller
        .call("go_fake", ctx_value(""))
        .expect("fakefn pelo builtin")
    {
        Value::Str(text) => assert_eq!(&*text, "fake"),
        other => panic!("esperava string, veio {other:?}"),
    }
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
    // Combo root+runtime+network: UM `fs` só — o gravável da raiz
    // de dados (não o read-only de `java/` por cima), com
    // `path.exists` presente pela união.
    match caller.call("go_combo", ctx_value("")).expect("fs do combo") {
        Value::Str(text) => assert_eq!(&*text, "wrote"),
        other => panic!("esperava string, veio {other:?}"),
    }
    assert_eq!(
        std::fs::read_to_string(root.join("combo.txt")).expect("combo escreveu na raiz"),
        "ok"
    );
    match caller
        .call("go_combo_path", ctx_value(""))
        .expect("path do combo")
    {
        Value::Str(text) => assert_eq!(&*text, "function"),
        other => panic!("esperava string, veio {other:?}"),
    }

    // start_on_boot(ctx) roda via run_routines_boot; routine(ctx) no tick due.
    // (O fake root não tem start_on_boot e não conta.)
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
