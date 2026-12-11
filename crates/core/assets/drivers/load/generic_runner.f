// Runner genérico de JVM (categoria `load`, capacidade `runtime`,
// meta `default = true`): o lado *load* de qualquer JVM.
// - `runtime_flags`: política de flags padrão (vale pra qualquer
//   HotSpot; o provedor pode ter o seu próprio load com o mesmo id
//   do download em `find/`).
// - `java_exe(ctx)`: devolve o caminho do executável — primeiro olha
//   fundo a pasta das JVMs gerenciadas (`fs` read-only da pasta
//   `java/`, só pra drivers `runtime`: vê tudo, não mexe em nada),
//   depois os candidatos de sistema do ctx. Não executa nada: só
//   retorna caminho (o núcleo roda `-version` e este driver extrai o
//   major da saída, em `java_major`).
// - `java_major(ctx)`: major a partir da saída de `java -version`
//   (`"1.8.0_392"` → 8 no esquema legado, `"17.0.9"` → 17 direto).
// O download das JVMs é o par em `find/` (ex.: temurin.f).
// Contrato: docs/FOGO/contratos/runtime.md (java_exe + runtime_flags).

function meta()
  return { id = "generic_runner", name = "Generic Runner",
           capabilities = ["runtime"], default = true }
end

// Flags padrão da JVM (política de desempenho — vive no driver, não no
// núcleo; heap incluso é literal daqui. Ajuste por instância: campo de
// argumentos Java da instância, aplicado depois.)
function runtime_flags(ctx)
  out = ["-Xms2G", "-Xmx2G"]
  if ctx.major >= 8 then
    push(out, "-XX:+UseG1GC")
    push(out, "-XX:+ParallelRefProcEnabled")
    push(out, "-XX:MaxGCPauseMillis=200")
    push(out, "-XX:+UnlockExperimentalVMOptions")
    push(out, "-XX:+DisableExplicitGC")
    push(out, "-XX:+AlwaysPreTouch")
    push(out, "-XX:G1NewSizePercent=30")
    push(out, "-XX:G1MaxNewSizePercent=40")
    push(out, "-XX:G1HeapRegionSize=8M")
    push(out, "-XX:G1ReservePercent=20")
    push(out, "-XX:G1HeapWastePercent=5")
    push(out, "-XX:G1MixedGCCountTarget=4")
    push(out, "-XX:InitiatingHeapOccupancyPercent=15")
    push(out, "-XX:G1MixedGCLiveThresholdPercent=90")
    push(out, "-XX:SurvivorRatio=32")
    push(out, "-XX:+PerfDisableSharedMem")
    push(out, "-XX:MaxTenuringThreshold=1")
    push(out, "-Dusing.aikars.flags=https://mcflags.emc.gs")
  end
  return out
end

function is_java_exe_path(path)
  parts = str.split(path, "/")
  if len(parts) < 2 then return false end
  file = parts[len(parts) - 1]
  return parts[len(parts) - 2] == "bin" and (file == "java.exe" or file == "java")
end

function java_exe(ctx)
  // 1) Pasta das JVMs gerenciadas, fundo (read-only): <major>/.../bin/java(.exe)
  prefix = tostring(ctx.major) .. "/"
  found = nil
  for _, path in fs.list_recursive("") do
    if found == nil and str.starts_with(path, prefix) and is_java_exe_path(path) then
      found = path
    end
  end
  if found != nil then
    if ctx.java_dir != nil then return ctx.java_dir .. "/" .. found end
    return found
  end
  // 2) Candidatos de sistema montados pelo núcleo (JAVA_HOME/PATH/pastas padrão).
  if ctx.candidates != nil then
    for _, candidate in ctx.candidates do
      if path.exists(candidate) then return candidate end
    end
  end
  return nil
end

function java_major(ctx)
  // Saída de `java -version`: o major vem do token entre aspas.
  parts = str.split(ctx.output, "\"")
  for _, part in parts do
    segs = str.split(part, ".")
    if len(segs) > 0 then
      head = str.split(segs[0], "_")[0]
      n = tonumber(head)
      if n != nil then
        if n == 1 then
          if len(segs) > 1 then return tonumber(str.split(segs[1], "_")[0]) end
          return nil
        end
        return n
      end
    end
  end
  return nil
end
