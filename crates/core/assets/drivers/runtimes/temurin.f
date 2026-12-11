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

function fetch_assets(major, arch, api_os)
  return http.request({
    method = "GET",
    url = "https://api.adoptium.net/v3/assets/feature_releases/" .. major .. "/ga",
    query = {
      architecture = arch,
      os = api_os,
      image_type = "jdk",
      vendor = "eclipse",
    },
  })
end

function entries_of(res, ctx, arch)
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
          arch = arch,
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

function runtime_versions(ctx)
  major = tostring(ctx.major)
  // A Adoptium chama o SO de "mac"; o host manda "macos".
  api_os = ctx.os
  if api_os == "macos" then api_os = "mac" end
  arch = ctx.arch
  res = fetch_assets(major, arch, api_os)
  // Sem build p/ o arch (ex.: Temurin 8 não tem macOS ARM): tenta x64
  // (Rosetta) em vez de falhar — vale p/ 404 e p/ lista vazia.
  if ctx.os == "macos" and ctx.arch == "aarch64" then
    if res.status != 200 then
      res = fetch_assets(major, "x64", api_os)
      arch = "x64"
    elseif len(entries_of(res, ctx, arch)) == 0 then
      res = fetch_assets(major, "x64", api_os)
      arch = "x64"
    end
  end
  if res.status != 200 then error("HTTP " .. tostring(res.status)) end
  return entries_of(res, ctx, arch)
end
