// Driver de fonte: CurseForge (Fogo).
// Contrato: docs/FOGO.md §6. API: https://docs.curseforge.com
// Requer FOGUEIRA_CURSEFORGE_API_KEY (ver docs/FOGO.md §5).

local BASE = "https://api.curseforge.com"

local KIND_ID = {
  mod = 6,
  modpack = 4471,
  resourcepack = 12,
  shader = 6552,
  world = 17,
}

local LOADER_ID = {
  forge = 1,
  fabric = 4,
  quilt = 5,
  neoforge = 6,
}

local function headers()
  return {
    Accept = "application/json",
    "x-api-key" = env.get("FOGUEIRA_CURSEFORGE_API_KEY") or "",
  }
end

function meta()
  return {
    api = 1,
    id = "curseforge",
    name = "CurseForge",
    kinds = ["mod", "resourcepack", "shader", "modpack", "world"],
    capabilities = ["search", "project", "versions"],
  }
end

function search(ctx)
  local query = {
    gameId = "432",
    searchFilter = ctx.query or "",
    pageSize = tostring(ctx.limit or 20),
    index = tostring(ctx.offset or 0),
    sortOrder = "desc",
  }
  if ctx.kind != nil then
    query["classId"] = tostring(KIND_ID[ctx.kind])
  end
  if ctx.game_version != nil then
    query["gameVersion"] = ctx.game_version
  end
  if ctx.loader != nil then
    query["modLoaderType"] = tostring(LOADER_ID[ctx.loader])
  end

  local res = http.request({
    method = "GET",
    url = BASE .. "/v1/mods/search",
    headers = headers(),
    query = query,
  })
  if res.status != 200 then
    error("curseforge search: HTTP " .. tostring(res.status))
  end

  local data = json.parse(res.body)
  local items = []
  for _, m in data.data do
    local author = nil
    if m.authors != nil and len(m.authors) > 0 then
      author = m.authors[0].name
    end
    local icon = nil
    if m.logo != nil then
      icon = m.logo.thumbnailUrl
    end
    push(items, {
      id = tostring(m.id),
      slug = m.slug,
      name = m.name,
      description = m.summary,
      icon = icon,
      downloads = m.downloadCount,
      author = author,
      kind = ctx.kind,
    })
  end
  return { total = data.pagination.totalCount, items = items }
end

function project(ctx)
  local res = http.request({
    method = "GET",
    url = BASE .. "/v1/mods/" .. ctx.project_id,
    headers = headers(),
  })
  if res.status != 200 then
    error("curseforge project: HTTP " .. tostring(res.status))
  end
  local p = json.parse(res.body).data
  return {
    id = tostring(p.id),
    slug = p.slug,
    name = p.name,
    description = p.summary,
    icon = nil,
    downloads = p.downloadCount,
  }
end

local function sha1_of(file)
  if file.hashes == nil then
    return nil
  end
  for _, h in file.hashes do
    if h.algo == 1 then
      return h.value
    end
  end
  return nil
end

local function map_file(f)
  return {
    url = f.downloadUrl,
    filename = f.fileName,
    size = f.fileLength,
    sha1 = sha1_of(f),
  }
end

function versions(ctx)
  local query = {}
  if ctx.game_version != nil then
    query["gameVersion"] = ctx.game_version
  end
  if ctx.loader != nil then
    query["modLoaderType"] = tostring(LOADER_ID[ctx.loader])
  end

  local res = http.request({
    method = "GET",
    url = BASE .. "/v1/mods/" .. ctx.project_id .. "/files",
    headers = headers(),
    query = query,
  })
  if res.status != 200 then
    error("curseforge versions: HTTP " .. tostring(res.status))
  end

  local data = json.parse(res.body).data
  local out = []
  for _, f in data do
    push(out, {
      version_id = tostring(f.id),
      name = f.displayName,
      game_versions = f.gameVersions,
      release_type = "release",
      files = [map_file(f)],
    })
  end
  return out
end
