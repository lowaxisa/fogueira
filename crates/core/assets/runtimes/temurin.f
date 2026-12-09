// Driver de runtime Eclipse Temurin (Adoptium).
// Contrato: docs/FOGO.md §6.4 (runtime_versions).

function meta()
  return { api = 1, id = "temurin", name = "Eclipse Temurin",
           capabilities = ["runtime"] }
end

function runtime_versions(ctx)
  local major = tostring(ctx.major)
  local res = http.request({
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

  local data = json.parse(res.body)
  local out = []
  for _, rel in data do
    for _, bin in rel.binaries do
      local pkg = bin.package
      if pkg != nil and pkg.link != nil then
        local archive = "tar.gz"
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
