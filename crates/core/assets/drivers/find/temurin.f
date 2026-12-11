// Driver de download de JVMs Eclipse Temurin (Adoptium) — categoria
// `find`, capacidade `runtime` (candidatos de download). Como carregar
// a JVM baixada (flags + detecção) é o par `load/generic_runner.f`
// (capacidade `runtime`, meta `default = true`): o núcleo emparelha
// pelo id do meta ou, sem par por id, pelo runner default.
// Contrato: docs/FOGO/contratos/runtime.md (runtime_versions).

function meta()
  return { id = "temurin", name = "Eclipse Temurin",
           capabilities = ["runtime", "network"] }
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
