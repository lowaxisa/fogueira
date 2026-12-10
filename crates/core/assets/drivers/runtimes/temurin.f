// Driver de runtime Eclipse Temurin (Adoptium).
// Contrato: docs/FOGO.md §6.4 (runtime_versions + runtime_flags).

function meta()
  return { id = "temurin", name = "Eclipse Temurin",
           capabilities = ["runtime"] }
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

function runtime_versions(ctx)
  major = tostring(ctx.major)
  res = http.request({
    method = "GET",
    url = "https://api.adoptium.net/v3/assets/feature_releases/" .. major .. "/ga",
    query = {
      architecture = ctx.arch,
      os = ctx.os,
      image_type = "jdk",
      vendor = "eclipse",
    },
  })
  if res.status != 200 then error("HTTP " .. tostring(res.status)) end

  data = json.parse(res.body)
  out = []
  for _, rel in data do
    for _, bin in rel.binaries do
      pkg = bin.package
      if pkg != nil and pkg.link != nil then
        archive = "tar.gz"
        if ctx.os == "windows" then archive = "zip" end
        push(out, {
          id = "temurin-" .. tostring(rel.version_data.semver),
          version = tostring(rel.version_data.semver),
          os = ctx.os,
          arch = ctx.arch,
          url = pkg.link,
          sha256 = pkg.checksum,
          size = pkg.size,
          archive = archive,
        })
      end
    end
  end
  return out
end
