// Driver de fonte: Modrinth (Fogo).
// Contrato: docs/FOGO/contratos/visao-geral.md. Base da API: https://docs.modrinth.com/api

BASE = "https://api.modrinth.com/v2"

function headers()
  return {
    "User-Agent" = "fogueira (Fogueira launcher)",
    Accept = "application/json",
  }
end

function meta()
  return {
    id = "modrinth",
    name = "Modrinth",
    kinds = ["mod", "resourcepack", "shader", "modpack", "datapack"],
    capabilities = ["search", "project", "versions", "hash_lookup", "network"],
  }
end

function map_file(f)
  return {
    url = f.url,
    filename = f.filename,
    sha1 = f.hashes.sha1,
    sha512 = f.hashes.sha512,
    size = f.size,
    primary = f.primary,
  }
end

function map_deps(deps)
  out = []
  if deps == nil then
    return out
  end
  for _, d in deps do
    push(out, {
      project_id = d.project_id,
      version_id = d.version_id,
      kind = d.dependency_type,
    })
  end
  return out
end

function map_version(v)
  files = []
  for _, f in v.files do
    push(files, map_file(f))
  end
  return {
    version_id = v.id,
    name = v.name,
    version_number = v.version_number,
    date_published = v.date_published,
    game_versions = v.game_versions,
    loaders = v.loaders,
    release_type = v.version_type,
    dependencies = map_deps(v.dependencies),
    files = files,
  }
end

function search(ctx)
  facets = []
  if ctx.kind != nil then
    push(facets, ["project_type:" .. ctx.kind])
  end
  if ctx.game_version != nil then
    push(facets, ["versions:" .. ctx.game_version])
  end
  if ctx.loader != nil then
    push(facets, ["categories:" .. ctx.loader])
  end

  res = http.request({
    method = "GET",
    url = BASE .. "/search",
    headers = headers(),
    query = {
      query = ctx.query or "",
      limit = tostring(ctx.limit or 20),
      offset = tostring(ctx.offset or 0),
      index = ctx.sort or "relevance",
      facets = json.encode(facets),
    },
  })
  if res.status != 200 then
    error("modrinth search: HTTP " .. tostring(res.status))
  end

  data = json.parse(res.body)
  items = []
  for _, h in data.hits do
    push(items, {
      id = h.project_id,
      slug = h.slug,
      name = h.title,
      description = h.description,
      icon = h.icon_url,
      downloads = h.downloads,
      author = h.author,
      kind = h.project_type,
    })
  end
  return { total = data.total_hits, items = items }
end

function project(ctx)
  res = http.request({
    method = "GET",
    url = BASE .. "/project/" .. ctx.project_id,
    headers = headers(),
  })
  if res.status != 200 then
    error("modrinth project: HTTP " .. tostring(res.status))
  end
  p = json.parse(res.body)
  return {
    id = p.id,
    slug = p.slug,
    name = p.title,
    description = p.description,
    icon = p.icon_url,
    downloads = p.downloads,
  }
end

function versions(ctx)
  query = {}
  if ctx.game_version != nil then
    query["game_versions"] = json.encode([ctx.game_version])
  end
  if ctx.loader != nil then
    query["loaders"] = json.encode([ctx.loader])
  end

  res = http.request({
    method = "GET",
    url = BASE .. "/project/" .. ctx.project_id .. "/version",
    headers = headers(),
    query = query,
  })
  if res.status != 200 then
    error("modrinth versions: HTTP " .. tostring(res.status))
  end

  data = json.parse(res.body)
  out = []
  for _, v in data do
    push(out, map_version(v))
  end
  return out
end

function hash_lookup(ctx)
  res = http.request({
    method = "GET",
    url = BASE .. "/version_file/" .. ctx.sha1,
    headers = headers(),
    query = { algorithm = "sha1" },
  })
  if res.status == 404 then
    return nil
  end
  if res.status != 200 then
    error("modrinth hash_lookup: HTTP " .. tostring(res.status))
  end
  return map_version(json.parse(res.body))
end
