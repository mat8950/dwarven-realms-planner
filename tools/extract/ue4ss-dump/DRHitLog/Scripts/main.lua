-- Logs the player's damage events (UE 5.8 builds, native DR classes) to ue4ss/DRHitLog.jsonl, to measure
-- what the planner cannot read from the tables: hits per cast, projectiles, pierce, ticks, minions, cadence.
--
-- How it works:
--   * At spawn (20 s after PlayerController:ClientRestart) and on Ctrl+F7, it scans the loaded UFunctions.
--     Every damage-like function of a DR native class or of a game blueprint is written to
--     ue4ss/DRHitLog-functions.txt and hooked once. Ability blueprints load when first used, so press
--     Ctrl+F7 again after casting each attack and sigil once.
--   * Each hooked call writes one JSON line: game time, function, self, and every parameter
--     (structs one level deep, objects as "Class Name").
--   * Ctrl+F8 writes a marker line ({"mark": n}) to cut the log into tests ("Bone Surge only", ...).
--   * Ctrl+F9 pauses or resumes logging.
--   * After LOG_CAP calls a function is only counted; the counts go out at each marker.
-- tools/validate/hitlog.py turns the log into per-segment tables.

local UEHelpers = require("UEHelpers")

local LOG_CAP = 20000
local OUT = "ue4ss/DRHitLog.jsonl"
local FUNCS = "ue4ss/DRHitLog-functions.txt"

local file = io.open(OUT, "a") or io.open("DRHitLog.jsonl", "a")
local pending = 0
local paused = false
local mark = 0
local hooked = {}     -- path -> true
local calls = {}      -- path -> count
local paramNames = {} -- path -> { {name, prop}, ... }

local function safe(f, default)
    local ok, v = pcall(f)
    if ok and v ~= nil then return v end
    return default
end

local function write(line)
    file:write(line, "\n")
    pending = pending + 1
    if pending >= 200 then
        file:flush()
        pending = 0
    end
end

local function jstr(s)
    s = tostring(s)
    s = s:gsub("\\", "\\\\"):gsub('"', '\\"'):gsub("[%c]", " ")
    return '"' .. s .. '"'
end

local function gameTime()
    return safe(function()
        local pc = UEHelpers.GetPlayerController()
        return UEHelpers.GetKismetSystemLibrary():GetGameTimeInSeconds(pc)
    end, os.clock())
end

-- Short "Class Name" of a UObject (or nil).
local function objName(o)
    return safe(function()
        if not o:IsValid() then return nil end
        return o:GetClass():GetFName():ToString() .. " " .. o:GetFName():ToString()
    end, nil)
end

local function propClass(p)
    return safe(function() return p:GetClass():GetFName():ToString() end, "?")
end

-- JSON of a value read from property `p`; structs go `depth` levels deep.
local serialize
serialize = function(v, p, depth)
    local t = type(v)
    if t == "number" then
        if v ~= v or v == math.huge or v == -math.huge then return "null" end
        return string.format("%.9g", v)
    end
    if t == "boolean" then return tostring(v) end
    if t == "string" then return jstr(v) end
    if t == "nil" then return "null" end
    local pc = p and propClass(p) or "?"
    if pc == "StructProperty" and depth > 0 then
        local st = safe(function() return p:GetStruct() end, nil)
        if st then
            local parts = {}
            safe(function()
                st:ForEachProperty(function(fp)
                    local name = fp:GetFName():ToString()
                    local fv = safe(function() return v[name] end, nil)
                    parts[#parts + 1] = jstr(name) .. ":" .. serialize(fv, fp, depth - 1)
                end)
                return true
            end)
            return "{" .. table.concat(parts, ",") .. "}"
        end
    end
    if pc == "ArrayProperty" then
        return safe(function() return '{"len":' .. v:GetArrayNum() .. "}" end, "null")
    end
    local n = objName(v)
    if n then return jstr(n) end
    local s = safe(function() return v:ToString() end, nil)
    if s then return jstr(s) end
    return jstr(t)
end

local function onCall(path, ctx, ...)
    local c = (calls[path] or 0) + 1
    calls[path] = c
    if paused or c > LOG_CAP then return end
    local args = { ... }
    local parts = {
        '"t":' .. string.format("%.4f", gameTime()),
        '"f":' .. jstr(path),
        '"self":' .. jstr(objName(safe(function() return ctx:get() end, nil)) or "?"),
    }
    local names = paramNames[path] or {}
    local ps = {}
    for i, a in ipairs(args) do
        local np = names[i]
        local v = safe(function() return a:get() end, nil)
        local key = np and np[1] or ("p" .. i)
        ps[#ps + 1] = jstr(key) .. ":" .. serialize(v, np and np[2], 2)
    end
    parts[#parts + 1] = '"p":{' .. table.concat(ps, ",") .. "}"
    write("{" .. table.concat(parts, ",") .. "}")
end

-- Which functions to hook, from the function's full name ("Function /Script/X.Class:Name").
local SKIP = { "^Get", "^Is", "^Can", "^Has", "^Calculate", "^Check", "^Should", "^Update.*UI", "Widget", "Tooltip",
    "Text$", "HitFlash", "HitGlow", "__DelegateSignature", "^ExecuteUbergraph", "Preview", "Breakdown" }
local KEEP = { "Damage", "Hit", "Cast", "Strike", "Sigil", "Attack", "Projectile", "Spawn", "Fire", "Proc", "Explode" }
local ENGINE = {
    ["/Script/Engine.GameplayStatics:ApplyDamage"] = true,
    ["/Script/Engine.GameplayStatics:ApplyPointDamage"] = true,
    ["/Script/Engine.GameplayStatics:ApplyRadialDamage"] = true,
    ["/Script/Engine.GameplayStatics:ApplyRadialDamageWithFalloff"] = true,
}

local function wanted(path, name)
    if ENGINE[path] then return true end
    local native = path:find("^/Script/[^.]+%.DR") ~= nil
    local game = path:find("^/Game/") ~= nil
    if not native and not game then return false end
    -- Blueprint handlers bound to overlap / hit events: where projectiles and areas land.
    if game and name:find("^BndEvt__") then
        return name:find("BeginOverlap") ~= nil or name:find("ComponentHit") ~= nil
    end
    for _, s in ipairs(SKIP) do
        if name:find(s) then return false end
    end
    for _, k in ipairs(KEEP) do
        if name:find(k) then return true end
    end
    return false
end

local function scan(reason)
    local listed, added = 0, 0
    local lines = {}
    for _, fn in ipairs(FindAllOf("Function") or {}) do
        local full = safe(function() return fn:GetFullName() end, nil)
        if full then
            local path = full:match("^%S+%s+(.+)$") or full
            local name = path:match(":([^:]+)$") or path
            if path:find("^/Script/[^.]+%.DR") or path:find("^/Game/DwarvenRealms") or path:find("^/Game/CombatBlueprints") then
                lines[#lines + 1] = path
                listed = listed + 1
            end
            if not hooked[path] and wanted(path, name) then
                local names = {}
                safe(function()
                    fn:ForEachProperty(function(p)
                        local isReturn = safe(function() return p:HasAnyPropertyFlags(0x400) end, false)
                        if not isReturn then names[#names + 1] = { p:GetFName():ToString(), p } end
                    end)
                    return true
                end)
                local ok, err = pcall(RegisterHook, path, function(ctx, ...) onCall(path, ctx, ...) end)
                hooked[path] = true
                if ok then
                    paramNames[path] = names
                    added = added + 1
                else
                    print("[DRHitLog] hook failed " .. path .. ": " .. tostring(err) .. "\n")
                end
            end
        end
    end
    table.sort(lines)
    local f = io.open(FUNCS, "w") or io.open("DRHitLog-functions.txt", "w")
    if f then
        f:write(table.concat(lines, "\n"), "\n")
        f:close()
    end
    write('{"scan":' .. jstr(reason) .. ',"t":' .. string.format("%.4f", gameTime()) .. ',"listed":' .. listed .. ',"hooked":' .. added .. "}")
    file:flush()
    print(string.format("[DRHitLog] %s: %d DR functions listed, %d new hooks\n", reason, listed, added))
end

local function writeCounts()
    local parts = {}
    for path, c in pairs(calls) do parts[#parts + 1] = jstr(path) .. ":" .. c end
    write('{"counts":{' .. table.concat(parts, ",") .. "}}")
end

write('{"start":' .. jstr(os.date("%Y-%m-%d %H:%M:%S")) .. "}")
file:flush()

RegisterHook("/Script/Engine.PlayerController:ClientRestart", function()
    ExecuteWithDelay(20000, function() ExecuteInGameThread(function() scan("spawn") end) end)
end)

RegisterKeyBind(Key.F7, { ModifierKey.CONTROL }, function()
    ExecuteInGameThread(function() scan("key") end)
end)

RegisterKeyBind(Key.F8, { ModifierKey.CONTROL }, function()
    mark = mark + 1
    writeCounts()
    write('{"mark":' .. mark .. ',"t":' .. string.format("%.4f", gameTime()) .. "}")
    file:flush()
    print("[DRHitLog] mark " .. mark .. "\n")
end)

RegisterKeyBind(Key.F9, { ModifierKey.CONTROL }, function()
    paused = not paused
    write('{"paused":' .. tostring(paused) .. ',"t":' .. string.format("%.4f", gameTime()) .. "}")
    file:flush()
    print("[DRHitLog] " .. (paused and "paused" or "resumed") .. "\n")
end)

print("[DRHitLog] loaded, logging to " .. OUT .. "\n")
