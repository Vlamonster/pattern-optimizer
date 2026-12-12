local args = {...}

-- Optimization server parameters
local HOST = "vlamonster.duckdns.org"
local PORT = 3939
local RETRY_DELAY = 5
local RETRIES = 3 -- Connection attempts before giving up
local TIMEOUT = 30

-- The GTNH version of the recipes, e.g. "2.7.3" or "2.8.4"; the server lists the versions it has when this one is unknown.
local VERSION = "2.9.2"

-- GTNH 2.9 reads and writes patterns as tables, with real fluids; older packs go through the database
-- and ae2fc fluid drops.
local TABLE_PATTERNS = VERSION:match("^2%.9") ~= nil

-- Interface and pattern parameters
local MAX_SLOT = 36
local MAX_ITEMS = 9 -- Entries read through the database on older packs
local MAX_ENTRIES = 512 -- Entries per pattern side
local MAX_AMOUNT = 2147483647 -- Pattern amounts are Java ints

-- Terminal colors
local RED = "\27[0;31m"
local YELLOW = "\27[0;33m"
local CYAN = "\27[0;36m"
local WHITE = "\27[0;97m"

-- Required OpenComputer libraries
local computer = require("computer")
local component = require("component")
local internet = require("internet")

-- Computer components; checked in checkSetup before use
local database = component.isAvailable("database") and component.database or nil
local interface = component.isAvailable("me_interface") and component.me_interface or nil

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
local json = ensureFile("dkjson.lua", "https://raw.githubusercontent.com/Vlamonster/pattern-optimizer/refs/heads/master/client/dkjson.lua")
local argparse = ensureFile("argparse.lua", "https://raw.githubusercontent.com/Vlamonster/pattern-optimizer/refs/heads/master/client/argparse.lua")
package.loaded.machines = nil -- Do not use cached version since user likely changes settings frequently
local machines = ensureFile("machines.lua", "https://raw.githubusercontent.com/Vlamonster/pattern-optimizer/refs/heads/master/client/machines.lua")

local function fail(message)
    io.stderr:write(message .. "\n")
    os.exit(1)
end

local function log(...)
    if not args.quiet then print(...) end
end

local function formatNumber(n)
    return tostring(n):reverse():gsub("(%d%d%d)", "%1,"):reverse():gsub("^,", "")
end

-- Text from the server without control characters, so it cannot send terminal escapes.
local function clean(text)
    return (tostring(text):gsub("%c", "?"))
end

local function formatNBT(nbt)
    return nbt ~= "" and ("(NBT: " .. clean(nbt) .. ")") or ""
end

local function isWhole(value, low, high)
    return type(value) == "number" and value == math.floor(value) and value >= low and value <= high
end

local function checkEntry(entry, where)
    if type(entry) ~= "table" then return where .. " is not an item" end
    if type(entry.id) ~= "string" or not entry.id:match("^[%w_%.%-]+:[%w_%.%-/]+$") then
        return where .. " has an invalid id"
    end
    if not isWhole(entry.amount, 1, MAX_AMOUNT) then return where .. " has an invalid amount" end
    if not isWhole(entry.meta, 0, 32767) then return where .. " has an invalid meta value" end
    if entry.nbt ~= nil and (type(entry.nbt) ~= "string" or #entry.nbt > 32768) then return where .. " has invalid NBT" end
    if entry.fluid ~= nil and (type(entry.fluid) ~= "string" or not entry.fluid:match("^[%w_%.%-]+$")) then
        return where .. " has an invalid fluid name"
    end
    if entry.ln ~= nil and type(entry.ln) ~= "string" then return where .. " has an invalid name" end
end

-- Checks a reply before anything is written into a pattern; returns why it is unusable, or nil.
local function checkResponse(response)
    if not isWhole(response.duration, 0, math.huge) then return "the reply has no valid duration" end
    for _, side in ipairs({"inputs", "outputs"}) do
        local entries = response[side]
        if type(entries) ~= "table" or #entries > MAX_ENTRIES then return "the reply has no valid " .. side end
        for i, entry in ipairs(entries) do
            local problem = checkEntry(entry, string.format("%s %d", side:sub(1, -2), i))
            if problem then return "the reply is invalid: " .. problem end
        end
    end
end

local function listMachines()
    print("Available machines:")
    for k, v in pairs(machines) do
        print(string.format("%-30s -> %s", k, v.id))
    end
    os.exit(0)
end

-- Connects to the server; returns the socket, or nil and why it failed.
local function openSocket()
    local lastError
    for attempt = 1, RETRIES do
        local ok, socket = pcall(internet.open, HOST, PORT)
        if ok and socket then
            socket:setTimeout(TIMEOUT)
            local connected, reason = pcall(socket.stream.socket.finishConnect)
            if connected then return socket end
            lastError = tostring(reason)
            socket:close()
        else
            lastError = tostring(socket or "no connection")
        end
        if attempt < RETRIES then
            print(string.format("Cannot reach %s:%d (%s), retrying in %d seconds...", HOST, PORT, lastError, RETRY_DELAY))
            os.sleep(RETRY_DELAY)
        end
    end
    return nil, string.format("cannot reach the optimization server %s:%d: %s", HOST, PORT, lastError)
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

-- Sends one request and reads the reply line. Reconnects when the connection drops. Returns the decoded
-- reply and the (possibly new) socket, or nil, the socket and why it failed.
local function sendAndGetResponse(socket, message)
    local encodedMessage = json.encode(message)
    for attempt = 1, RETRIES do
        if not socket then
            local reason
            socket, reason = openSocket()
            if not socket then return nil, nil, reason end
        end
        local ok, line = pcall(function()
            socket:write(encodedMessage)
            socket:flush()
            return socket:read()
        end)
        if ok and line then
            local response, _, decodeError = json.decode(line)
            if type(response) ~= "table" then
                return nil, socket, "the server sent an unreadable reply (" .. tostring(decodeError) .. ")"
            end
            return response, socket
        end
        print("Lost the connection to the server" .. (ok and "" or (": " .. tostring(line))) .. ", reconnecting...")
        pcall(socket.close, socket)
        socket = nil
    end
    return nil, nil, "the server did not answer"
end

local function countEntries(list)
    local count = 0
    for index in pairs(list or {}) do count = math.max(count, index) end
    return count
end

-- Writes entry i of a pattern: plain tables on GTNH 2.9 (the database only for items with NBT), the
-- database on older packs.
local function setEntry(setFunction, slot, i, v)
    if (not TABLE_PATTERNS or (not v.fluid and v.nbt ~= "")) and not database then
        error("an Adapter with a Database upgrade is needed to write " .. tostring(v.ln))
    end
    if not TABLE_PATTERNS then
        database.set(i, v.id, v.meta, v.nbt)
        setFunction(slot, database.address, i, v.amount, i)
        database.clear(i)
    elseif v.fluid then
        assert(setFunction(slot, i, {name = v.fluid, size = v.amount}, "fluid"), "could not write fluid " .. v.ln)
    elseif v.nbt ~= "" then
        database.set(1, v.id, v.meta, v.nbt)
        assert(setFunction(slot, i, database.address, 1, v.amount), "could not write " .. v.ln)
        database.clear(1)
    else
        assert(setFunction(slot, i, {name = v.id, damage = v.meta, size = v.amount}, "item"), "could not write " .. v.ln)
    end
end

local function handleItems(kind, items, slot, previousCount)
    if type(items) ~= "table" then error("the server's reply has no " .. kind) end
    log(string.format("  %s>>%s %s:", YELLOW, WHITE, kind:upper()))
    local setFunction = kind == "inputs" and interface.setInterfacePatternInput or interface.setInterfacePatternOutput
    for i, v in ipairs(items) do
        local identifier = clean(v.fluid and (v.ln or v.fluid) or string.format("%s:%d", v.ln or v.id, v.meta))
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

-- The slots given with --slots ("3", "10,12" or "10-12"), as a set; nil for all slots.
local function parseSlots(text)
    if not text then return nil end
    local slots = {}
    for part in text:gmatch("[^,]+") do
        local first, last = part:match("^%s*(%d+)%s*%-%s*(%d+)%s*$")
        if not first then first = part:match("^%s*(%d+)%s*$"); last = first end
        first, last = tonumber(first), tonumber(last)
        if not first or first < 1 or last > MAX_SLOT or first > last then return nil, part end
        for slot = first, last do slots[slot] = true end
    end
    return slots
end

-- Stops before connecting when something the run needs is missing.
local function checkSetup()
    if args.slots then
        local slots, bad = parseSlots(args.slots)
        if not slots then
            fail(string.format("--slots must be slot numbers from 1 to %d like 3, 10,12 or 10-12, not '%s'", MAX_SLOT, tostring(bad or args.slots)))
        end
        args.slotSet = slots
    end
    if not machines[args.machine] then
        fail("Machine '" .. args.machine .. "' not found in machines.lua. Use `optimize list` to view available machines")
    end
    if not interface then
        fail("No ME Interface found. Connect one through an Adapter")
    end
    if not TABLE_PATTERNS and not database then
        fail("No Database found. Put a Database upgrade in an Adapter next to the interface")
    end
    local ticks, multiplier = tonumber(args.ticks), args.multiplier and tonumber(args.multiplier)
    if not ticks or ticks < 1 then fail("--ticks must be a positive number, not '" .. tostring(args.ticks) .. "'") end
    if args.multiplier and (not multiplier or multiplier < 1) then
        fail("--multiplier must be a positive number, not '" .. tostring(args.multiplier) .. "'")
    end
end

-- Server errors that come from the request as a whole, so every other slot would fail the same way.
local FATAL_CODES = {unknown_version = true, recipe_file = true}

-- Optimizes the pattern in one slot. Returns the socket to keep using, and on failure an error message and whether
-- the remaining slots should be skipped.
local function optimizeSlot(socket, slot)
    local ok, message = pcall(prepareMessage, slot)
    if not ok then return socket, "could not read the pattern: " .. tostring(message) end
    local pattern = TABLE_PATTERNS and interface.getInterfacePattern(slot) or {}

    local response, newSocket, reason = sendAndGetResponse(socket, message)
    if not response then return newSocket, reason end
    if response.error then
        local problem = "server: " .. clean(response.error) .. (response.code and (" [" .. clean(response.code) .. "]") or "")
        return newSocket, problem, FATAL_CODES[response.code] == true
    end
    local problem = checkResponse(response)
    if problem then return newSocket, problem .. "; the pattern was not changed" end
    for _, side in ipairs({response.inputs, response.outputs}) do
        for _, entry in ipairs(side) do entry.nbt = entry.nbt or "" end
    end

    local written, writeError = pcall(function()
        handleItems("inputs", response.inputs, slot, countEntries(pattern.inputs))
        handleItems("outputs", response.outputs, slot, countEntries(pattern.outputs))
    end)
    if not written then
        return newSocket, "writing the pattern failed, it may be partly rewritten: " .. tostring(writeError)
    end
    log(string.format("  %s>>%s DURATION: ", YELLOW, WHITE))
    log(string.format("    %s-%s %.2fs / %dt", CYAN, WHITE, response.duration / 20, response.duration))
    if response.multiplier then
        log(string.format("    %s-%s %s x the recipe, %s per run", CYAN, WHITE,
            formatNumber(response.multiplier), formatNumber(response.parallel)))
    end
    return newSocket
end

local function optimize()
    checkSetup()
    local socket, reason = openSocket()
    if not socket then fail(reason) end

    local optimized, failures = 0, {}
    for slot = 1, MAX_SLOT do
        if (not args.slotSet or args.slotSet[slot]) and interface.getInterfacePattern(slot) then
            log(string.format("%s[%s SLOT %d %s]%s", RED, WHITE, slot, RED, WHITE))
            local problem, fatal
            socket, problem, fatal = optimizeSlot(socket, slot)
            if problem then
                print(string.format("  %s!! %s%s", RED, problem, WHITE))
                table.insert(failures, string.format("slot %d: %s", slot, problem))
            else
                optimized = optimized + 1
            end
            log("--------------------------------------------------------")
            if fatal then
                print(string.format("  %s!! Stopped: the other patterns would fail the same way.%s", RED, WHITE))
                break
            end
            if not socket then break end -- The server is gone; the rest would fail the same way.
        end
    end
    if socket then pcall(socket.close, socket) end

    print(string.format("Optimized %d pattern(s), %d failed.", optimized, #failures))
    for _, failure in ipairs(failures) do print("  " .. failure) end
    computer.beep()
    if #failures > 0 then
        computer.beep(440, 0.5)
        os.exit(1)
    end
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
run:option("-S --slots", "Only optimize these interface slots, e.g. 3, 10,12 or 10-12.")
parser:command("list", "Display a list of available machines."):action(listMachines)
args = parser:parse(args)

if args.machine then
    if args.batch then args.ticks = 127 end
    optimize()
end
