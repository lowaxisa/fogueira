// Lado `load` do runtime Eclipse Temurin (categoria `load`, capacidade
// `runtime-load`): como carregar a JVM (flags padrão do provedor).
// O download das JVMs é o par `find/temurin.f` (mesmo id, outra pasta) —
// o núcleo emparelha download/load pelo id do meta, sem conhecer nome.
// Contrato: docs/FOGO.md (runtime_flags).

function meta()
  return { id = "temurin", name = "Eclipse Temurin (load)",
           capabilities = ["runtime-load"] }
end

// Flags padrão da JVM (política de desempenho do provedor — vive no
// driver, não no núcleo; heap incluso é literal daqui. Ajuste por
// instância: campo de argumentos Java da instância, aplicado depois.)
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
