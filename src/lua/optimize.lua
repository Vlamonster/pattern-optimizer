local args = {...}

-- Optimization server parameters
local HOST =  "vlamonster.jonathanb.nl" -- If this host does not resolve, try "vlamonster.duckdns.org"
local PORT = 3939
local RETRY_DELAY = 5
local TIMEOUT = 30

-- Uncomment exactly one
local VERSION = "2.9.2"
--local VERSION = "2.8.0-beta-1"
--local VERSION = "2.7.3"
--local VERSION = "n987"

-- GTNH 2.9 reads and writes patterns as tables, with real fluids; older packs go through the database
-- and ae2fc fluid drops.
local TABLE_PATTERNS = VERSION:match("^2%.9") ~= nil

-- Interface and pattern parameters
local MAX_SLOT = 36
local MAX_ITEMS = 9

-- Terminal colors
local RED = "\27[0;31m"
local YELLOW = "\27[0;33m"
local CYAN = "\27[0;36m"
local WHITE = "\27[0;97m"

-- Required OpenComputer libraries
local computer = require("computer")
local component = require("component")
local internet = require("internet")

-- Computer components
local database = component.database
local interface = component.me_interface

local function downloadFile(filename, url)
    if not os.execute("wget " .. url .. " " .. filename) then
        print("Failed to install " .. filename)
        os.exit(1)
    end
end

local function ensureFile(filename, url)
  local file = io.open(filename, "r")
  if file then
    file:close()
  else
    print("Missing " .. filename)
    downloadFile(filename, url)
  end
  return require(filename:gsub("%.lua$", ""))
end

-- Ensure external dependencies are loaded
local json = ensureFile("dkjson.lua", "https://raw.githubusercontent.com/Vlamonster/pattern-optimizer/refs/heads/master/src/lua/dkjson.lua")
local argparse = ensureFile("argparse.lua", "https://raw.githubusercontent.com/Vlamonster/pattern-optimizer/refs/heads/master/src/lua/argparse.lua")
package.loaded.machines = nil -- Do not use cached version since user likely changes settings frequently
local machines = ensureFile("machines.lua", "https://raw.githubusercontent.com/Vlamonster/pattern-optimizer/refs/heads/master/src/lua/machines.lua")

local function log(...)
  if not args.quiet then print(...) end
end

local function formatNumber(n)
    return tostring(n):reverse():gsub("(%d%d%d)", "%1,"):reverse():gsub("^,", "")
end

local function formatNBT(nbt)
    return nbt ~= "" and ("(NBT: " .. nbt .. ")") or ""
end

local function listMachines()
  print("Available machines:")
  for k, v in pairs(machines) do
    print(string.format("%-30s -> %s", k, v.id))
  end
  os.exit(0)
end

local function openSocket()
    local socket
    repeat
        socket = internet.open(HOST, PORT)
        if not socket then
            print("Connection failed. Retrying in " .. RETRY_DELAY .. " seconds...")
            os.sleep(RETRY_DELAY)
        end
    until socket
    socket:setTimeout(TIMEOUT)
    socket.stream.socket.finishConnect()
    return socket
end

-- An entry of getInterfacePattern in the request format: fluids become fluid drops.
local function requestEntry(entry)
    if entry.damage == nil then
        return {label = "drop of " .. entry.label, name = "ae2fc:fluid_drop", damage = 0, maxSize = 64,
                fluidDrop = {label = entry.label, name = entry.name}}
    end
    return {label = entry.label, name = entry.name, damage = entry.damage, maxSize = entry.maxSize}
end

local function readFromDatabase(slot, store)
    local entries = {}
    for i = 1, MAX_ITEMS do
        store(slot, i, database.address, i)
        local entry = database.get(i)
        if not entry then break end
        table.insert(entries, entry)
        database.clear(i)
    end
    return entries
end

local function readEntries(list)
    local entries = {}
    for _, entry in pairs(list or {}) do
        table.insert(entries, requestEntry(entry))
    end
    return entries
end

local function prepareMessage(slot)
    local message = {
        version = VERSION,
        machine = machines[args.machine],
        ticks = tonumber(args.ticks),
        skip = args.skip,
        restore = args.restore,
        multiplier = tonumber(args.multiplier),
    }
    if TABLE_PATTERNS then
        local pattern = interface.getInterfacePattern(slot)
        message.inputs = readEntries(pattern.inputs)
        message.outputs = readEntries(pattern.outputs)
    else
        message.inputs = readFromDatabase(slot, interface.storeInterfacePatternInput)
        message.outputs = readFromDatabase(slot, interface.storeInterfacePatternOutput)
    end
    return message
end

local function sendAndGetResponse(socket, message)
    local encodedMessage = json.encode(message)
    socket:write(encodedMessage)
    socket:flush()
    local response = socket:read()
    while not response do
        print("Connection failed. Retrying in " .. tostring(RETRY_DELAY) .. " seconds...")
        os.sleep(RETRY_DELAY)
        socket:close()
        socket = openSocket()
        socket:write(encodedMessage)
        socket:flush()
        response = socket:read()
    end
    return json.decode(response)
end

local function countEntries(list)
    local count = 0
    for index in pairs(list or {}) do count = math.max(count, index) end
    return count
end

-- Writes entry i of a pattern: plain tables on GTNH 2.9 (the database only for items with NBT), the
-- database on older packs.
local function setEntry(setFunction, slot, i, v)
    if not TABLE_PATTERNS then
        database.set(i, v.id, v.meta, v.nbt)
        setFunction(slot, database.address, i, v.amount, i)
        database.clear(i)
    elseif v.fluid then
        assert(setFunction(slot, i, {name = v.fluid, size = v.amount}, "fluid"))
    elseif v.nbt ~= "" then
        database.set(1, v.id, v.meta, v.nbt)
        assert(setFunction(slot, i, database.address, 1, v.amount))
        database.clear(1)
    else
        assert(setFunction(slot, i, {name = v.id, damage = v.meta, size = v.amount}, "item"))
    end
end

local function handleItems(type, items, slot, previousCount)
    log(string.format("  %s>>%s %s:", YELLOW, WHITE, type:upper()))
    local setFunction = type == "inputs" and interface.setInterfacePatternInput or interface.setInterfacePatternOutput
    for i, v in ipairs(items) do
        local identifier = v.fluid and v.ln or string.format("%s:%d", v.ln or v.id, v.meta)
        local amount = formatNumber(v.amount) .. (v.fluid and " L" or "")
        local nbt = v.fluid and "" or formatNBT(v.nbt)
        log(string.format("    %s-%s %-40s %sx%s %-15s%s", CYAN, WHITE, identifier, CYAN, WHITE, amount, nbt))
        setEntry(setFunction, slot, i, v)
    end
    -- Remove leftover entries, last first so the indices do not shift.
    if TABLE_PATTERNS then
        for i = previousCount, #items + 1, -1 do setFunction(slot, i) end
    end
end

local function optimize()
    -- Set up connection to optimization server
    local socket = openSocket()
    if not machines[args.machine] then
        print("Machine '" .. args.machine .. "' not found in machines.lua. Use `optimize list` to view available machines")
        os.exit(1)
    end
    for slot = 1, MAX_SLOT do
        if interface.getInterfacePattern(slot) then
            log(string.format("%s[%s SLOT %d %s]%s", RED, WHITE, slot, RED, WHITE));
            local message = prepareMessage(slot)
            local pattern = TABLE_PATTERNS and interface.getInterfacePattern(slot) or {}
            local response = sendAndGetResponse(socket, message)
            if response.error then
                print(response.error)
            else
                handleItems("inputs", response.inputs, slot, countEntries(pattern.inputs))
                handleItems("outputs", response.outputs, slot, countEntries(pattern.outputs))
                log(string.format("  %s>>%s DURATION: ", YELLOW, WHITE))
                log(string.format("    %s-%s %.2fs / %dt", CYAN, WHITE, response.duration / 20, response.duration))
                if response.multiplier then
                    log(string.format("    %s-%s %s x the recipe, %s per run", CYAN, WHITE,
                        formatNumber(response.multiplier), formatNumber(response.parallel)))
                end
                log("--------------------------------------------------------")
            end
        end
    end
    computer.beep()
    socket:close()
    os.exit(0)
end

-- Argument parsing
local parser = argparse("optimize", "A tool for optimizing crafting patterns.")
local run = parser:command("run", "Optimize patterns for a specified machine.")
run:argument("machine", "The target machine to use for optimization.")
run:flag("-q --quiet", "Suppress all output except for errors.")
run:flag("-b --batch", "Run for approximately 127 ticks, unless the recipe requires more time.")
run:flag("-s --skip", "Skip patterning non-consumed items.")
run:flag("-r --restore", "Restores missing outputs.")
run:option("-t --ticks", "Run for approximately <ticks> ticks, unless the recipe requires more time.", "20")
run:option("-m --multiplier", "Generate a pattern for <multiplier> times the base recipe without optimizing.")
parser:command("list", "Display a list of available machines."):action(listMachines)
args = parser:parse(args)

if args.machine then
    if args.batch then args.ticks = 127 end
    optimize()
end
