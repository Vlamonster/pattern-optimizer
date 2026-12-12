-- Tests for optimize.lua with mocked OpenComputers components and a scripted server.
-- Run from the client folder: lua5.3 tests/run.lua

package.path = "./?.lua;" .. package.path
local json = require("dkjson")

local realPrint, realExit, realStderr = print, os.exit, io.stderr

local STEEL = {name = "gregtech:gt.metaitem.01", damage = 11305, label = "Steel Ingot", maxSize = 64, size = 1}
local SHAPE = {name = "gregtech:gt.metaitem.01", damage = 32351, label = "Extruder Shape (Rod)", maxSize = 64, size = 1}
local ROD = {name = "gregtech:gt.metaitem.01", damage = 23305, label = "Steel Rod", maxSize = 64, size = 2}

local function copy(value)
    if type(value) ~= "table" then return value end
    local result = {}
    for k, v in pairs(value) do result[k] = copy(v) end
    return result
end

local function reply(fields)
    local base = {
        inputs = {{id = "gregtech:gt.metaitem.01", meta = 11305, amount = 22, ln = "Steel Ingot", nbt = ""},
                  {id = "gregtech:gt.metaitem.01", meta = 32351, amount = 1, ln = "Extruder Shape (Rod)", nbt = ""}},
        outputs = {{id = "gregtech:gt.metaitem.01", meta = 23305, amount = 44, ln = "Steel Rod", nbt = ""}},
        duration = 32, multiplier = 22, parallel = 22,
    }
    for k, v in pairs(fields or {}) do base[k] = v end
    return json.encode(base)
end

-- Runs optimize.lua once. `world` sets up the mocks:
--   patterns   slot -> {inputs, outputs} as getInterfacePattern returns them
--   replies    list of reply lines (nil = connection dropped), one per request
--   connect    false to make every connection fail
--   components which components exist (default: me_interface and database)
-- Returns a result with the exit code, the printed text, the requests sent and the patterns afterwards.
local function run(arguments, world)
    local result = {output = {}, requests = {}, writes = {}, connections = 0}
    local patterns = copy(world.patterns or {})
    local replies = copy(world.replies or {})
    local present = world.components or {me_interface = true, database = true}
    local database = {address = "db", entries = {}}
    function database.set(i, id, meta, nbt) database.entries[i] = {id = id, meta = meta, nbt = nbt}; return true end
    function database.clear(i) database.entries[i] = nil; return true end
    function database.get(i) return database.entries[i] end

    local function setter(side)
        return function(slot, index, detail, kind, size)
            if world.failWrite == slot then error("Invalid index!") end
            local pattern = patterns[slot]
            pattern[side] = pattern[side] or {}
            table.insert(result.writes, {slot = slot, side = side, index = index, detail = detail, kind = kind, size = size})
            if detail == nil then
                table.remove(pattern[side], index)
            elseif detail == "db" then
                local entry = database.entries[kind]
                pattern[side][index] = {name = entry.id, damage = entry.meta, size = size, nbt = entry.nbt}
            elseif kind == "fluid" then
                pattern[side][index] = {name = detail.name, amount = detail.size, size = detail.size}
            else
                pattern[side][index] = {name = detail.name, damage = detail.damage, size = detail.size}
            end
            return true
        end
    end

    local interface = {
        getInterfacePattern = function(slot) return patterns[slot] end,
        setInterfacePatternInput = setter("inputs"),
        setInterfacePatternOutput = setter("outputs"),
    }
    package.loaded.component = {
        isAvailable = function(name) return present[name] == true end,
        me_interface = present.me_interface and interface or nil,
        database = present.database and database or nil,
    }
    package.loaded.computer = {beep = function() end}
    package.loaded.internet = {open = function()
        result.connections = result.connections + 1
        if world.connect == false then return nil, "connection refused" end
        local socket = {}
        function socket.setTimeout() end
        socket.stream = {socket = {finishConnect = function() return true end}}
        function socket.write(_, data) table.insert(result.requests, (json.decode(data))) end
        function socket.flush() end
        function socket.read()
            if #replies == 0 then return nil end
            local line = table.remove(replies, 1)
            if line == false then return nil end
            return line
        end
        function socket.close() end
        return socket
    end}

    os.sleep = function() end
    print = function(...)
        local parts = {}
        for i = 1, select("#", ...) do parts[i] = tostring(select(i, ...)) end
        table.insert(result.output, table.concat(parts, "\t"))
    end
    io.stderr = {write = function(_, text) table.insert(result.output, text) end}
    os.exit = function(code) result.exit = code or 0; error("__exit__", 0) end

    local chunk = assert(loadfile("optimize.lua"))
    local ok, problem = pcall(chunk, table.unpack(arguments))
    print, os.exit, io.stderr = realPrint, realExit, realStderr
    if not ok and problem ~= "__exit__" then error("optimize.lua crashed: " .. tostring(problem), 0) end

    result.text = table.concat(result.output, "\n"):gsub("\27%[[%d;]*m", "")
    result.patterns = patterns
    return result
end

local tests, failures = {}, 0
local function test(name, body) table.insert(tests, {name = name, body = body}) end
local function check(condition, message, result)
    if not condition then
        error(message .. (result and ("\n--- output:\n" .. result.text) or ""), 2)
    end
end

local function extruderPatterns()
    return {[1] = {inputs = {copy(STEEL), copy(SHAPE)}, outputs = {copy(ROD)}}}
end

test("optimizes a pattern and reports it", function()
    local result = run({"run", "extruder"}, {patterns = extruderPatterns(), replies = {reply()}})
    check(result.exit == 0, "exit code " .. tostring(result.exit), result)
    local pattern = result.patterns[1]
    check(pattern.inputs[1].size == 22 and pattern.inputs[2].size == 1, "input amounts", result)
    check(pattern.outputs[1].size == 44, "output amount", result)
    check(result.text:find("1.60s / 32t", 1, true), "duration shown", result)
    check(result.text:find("22 x the recipe, 22 per run", 1, true), "multiplier shown", result)
    check(result.text:find("Optimized 1 pattern(s), 0 failed.", 1, true), "summary", result)
end)

test("sends the pattern and options to the server", function()
    local result = run({"run", "extruder", "-t", "200", "-s", "-r"}, {patterns = extruderPatterns(), replies = {reply()}})
    local request = result.requests[1]
    check(request.version == "2.9.2" and request.ticks == 200, "version and ticks", result)
    check(request.skip == true and request.restore == true, "flags", result)
    check(request.machine.id == "Industrial Extrusion Machine", "machine from machines.lua", result)
    check(#request.inputs == 2 and request.inputs[1].name == STEEL.name and request.inputs[1].damage == 11305, "inputs", result)
    check(request.inputs[1].maxSize == 64, "stack size", result)
end)

test("-b means 127 ticks", function()
    local result = run({"run", "extruder", "-b"}, {patterns = extruderPatterns(), replies = {reply()}})
    check(result.requests[1].ticks == 127, "ticks " .. tostring(result.requests[1].ticks), result)
end)

test("fluids are sent as drops and written as fluids", function()
    local patterns = {[1] = {inputs = {{name = "liquidnitrogen", label = "Liquid Nitrogen", amount = 1000, size = 1000}},
                             outputs = {{name = "nitrogen", label = "Nitrogen", amount = 1000, size = 1000}}}}
    local answer = reply({
        inputs = {{id = "ae2fc:fluid_drop", meta = 0, amount = 40000, ln = "Liquid Nitrogen", fluid = "liquidnitrogen",
                   nbt = "{Fluid: \"liquidnitrogen\"}"}},
        outputs = {{id = "ae2fc:fluid_drop", meta = 0, amount = 40000, ln = "Nitrogen", fluid = "nitrogen",
                    nbt = "{Fluid: \"nitrogen\"}"}},
    })
    local result = run({"run", "electrolyzer"}, {patterns = patterns, replies = {answer}})
    local input = result.requests[1].inputs[1]
    check(input.name == "ae2fc:fluid_drop" and input.fluidDrop.name == "liquidnitrogen", "fluid drop request", result)
    check(result.writes[1].kind == "fluid" and result.writes[1].detail.name == "liquidnitrogen", "written as fluid", result)
    check(result.patterns[1].inputs[1].size == 40000, "fluid amount", result)
    check(result.text:find("40,000 L", 1, true), "litres shown", result)
end)

test("items with NBT go through the database", function()
    local answer = reply({inputs = {{id = "minecraft:written_book", meta = 0, amount = 3, ln = "Book", nbt = "{pages:[]}"}}})
    local result = run({"run", "extruder"}, {patterns = extruderPatterns(), replies = {answer}})
    check(result.exit == 0, "exit code", result)
    check(result.writes[1].detail == "db", "written from the database", result)
    check(result.patterns[1].inputs[1].nbt == "{pages:[]}", "NBT kept", result)
end)

test("leftover entries are removed", function()
    local patterns = extruderPatterns()
    table.insert(patterns[1].outputs, {name = "minecraft:stone", damage = 0, label = "Stale", maxSize = 64, size = 1})
    local result = run({"run", "extruder", "-s"}, {patterns = patterns,
        replies = {reply({inputs = {{id = "gregtech:gt.metaitem.01", meta = 11305, amount = 22, ln = "Steel Ingot", nbt = ""}}})}})
    check(#result.patterns[1].inputs == 1, "shape removed with -s", result)
    check(#result.patterns[1].outputs == 1, "stale output removed", result)
end)

test("server errors are shown per slot and the run fails", function()
    local patterns = extruderPatterns()
    patterns[2] = copy(patterns[1])
    local result = run({"run", "extruder"}, {patterns = patterns,
        replies = {json.encode({error = "Recipe not found for the given inputs", code = "recipe_not_found"}), reply()}})
    check(result.exit == 1, "exit code", result)
    check(result.text:find("slot 1: server: Recipe not found for the given inputs [recipe_not_found]", 1, true), "error listed", result)
    check(result.text:find("Optimized 1 pattern(s), 1 failed.", 1, true), "other slot still done", result)
    check(result.patterns[1].inputs[1].size == 1, "failed slot untouched", result)
    check(result.patterns[2].inputs[1].size == 22, "next slot written", result)
end)

test("an unknown version stops the run at the first slot", function()
    local patterns = extruderPatterns()
    patterns[2] = copy(patterns[1])
    local result = run({"run", "extruder"}, {patterns = patterns, replies = {json.encode({
        error = "Unknown recipe version '2.9.2'. Available: 2.7.3, 2.8.4", code = "unknown_version"}), reply()}})
    check(result.exit == 1, "exit code", result)
    check(result.text:find("slot 1: server: Unknown recipe version '2.9.2'. Available: 2.7.3, 2.8.4 [unknown_version]", 1,
        true), "error listed", result)
    check(result.text:find("Stopped: the other patterns would fail the same way.", 1, true), "stop explained", result)
    check(result.text:find("Optimized 0 pattern(s), 1 failed.", 1, true), "second slot not tried", result)
    check(result.patterns[2].inputs[1].size == 1, "second slot untouched", result)
end)

test("invalid replies never reach the pattern", function()
    local bad = {
        reply({inputs = {{id = "gregtech:gt.metaitem.01", meta = 1, amount = -5}}}),
        reply({inputs = {{id = "not an id", meta = 1, amount = 5}}}),
        reply({inputs = {{id = "a:b", meta = 1.5, amount = 5}}}),
        reply({inputs = {{id = "a:b", meta = 1, amount = 3000000000}}}),
        reply({inputs = {{id = "a:b", meta = 1, amount = 1, fluid = "bad fluid!"}}}),
        reply({duration = "soon"}),
        reply({outputs = "none"}),
        "not json at all",
    }
    for i, answer in ipairs(bad) do
        local result = run({"run", "extruder"}, {patterns = extruderPatterns(), replies = {answer}})
        check(result.exit == 1, "reply " .. i .. " accepted", result)
        check(#result.writes == 0, "reply " .. i .. " was written", result)
        check(result.patterns[1].inputs[1].size == 1, "reply " .. i .. " changed the pattern", result)
    end
end)

test("terminal escapes from the server are neutralised", function()
    local result = run({"run", "extruder"}, {patterns = extruderPatterns(),
        replies = {json.encode({error = "evil\27[2J\27[31m", code = "x\27"})}})
    local raw = table.concat(result.output, "\n")
    check(not raw:find("\27[2J", 1, true), "escape printed", result)
    check(result.text:find("evil?[2J?[31m", 1, true), "cleaned text shown", result)
end)

test("a failed write is reported and the run continues", function()
    local patterns = extruderPatterns()
    patterns[2] = copy(patterns[1])
    local result = run({"run", "extruder"}, {patterns = patterns, replies = {reply(), reply()}, failWrite = 1})
    check(result.exit == 1, "exit code", result)
    check(result.text:find("slot 1: writing the pattern failed, it may be partly rewritten", 1, true), "reported", result)
    check(result.patterns[2].inputs[1].size == 22, "next slot written", result)
end)

test("a dropped connection is retried", function()
    local result = run({"run", "extruder"}, {patterns = extruderPatterns(), replies = {false, reply()}})
    check(result.exit == 0, "exit code", result)
    check(result.connections == 2, "reconnected " .. result.connections .. " times", result)
    check(result.text:find("Lost the connection", 1, true), "drop reported", result)
end)

test("an unreachable server stops the run with a message", function()
    local result = run({"run", "extruder"}, {patterns = extruderPatterns(), connect = false})
    check(result.exit == 1, "exit code", result)
    check(result.connections == 3, "three attempts, not " .. result.connections, result)
    check(result.text:find("cannot reach the optimization server", 1, true), "message", result)
    check(result.patterns[1].inputs[1].size == 1, "pattern untouched", result)
end)

test("setup problems stop before connecting", function()
    local cases = {
        {{"run", "nonexistent"}, {}, "not found in machines.lua"},
        {{"run", "extruder"}, {components = {database = true}}, "No ME Interface found"},
        {{"run", "extruder", "-t", "soon"}, {}, "--ticks must be a positive number"},
        {{"run", "extruder", "-t", "0"}, {}, "--ticks must be a positive number"},
        {{"run", "extruder", "-m", "lots"}, {}, "--multiplier must be a positive number"},
        {{"run", "extruder", "-m", "0"}, {}, "--multiplier must be a positive number"},
    }
    for _, case in ipairs(cases) do
        local world = case[2]
        world.patterns = extruderPatterns()
        local result = run(case[1], world)
        check(result.exit == 1, table.concat(case[1], " ") .. ": exit code", result)
        check(result.connections == 0, table.concat(case[1], " ") .. ": connected", result)
        check(result.text:find(case[3], 1, true), table.concat(case[1], " ") .. ": message", result)
    end
end)

test("--slots limits the slots that are touched", function()
    local patterns = extruderPatterns()
    patterns[2] = copy(patterns[1])
    patterns[3] = copy(patterns[1])
    local result = run({"run", "extruder", "--slots", "2-3"}, {patterns = patterns, replies = {reply(), reply()}})
    check(result.exit == 0, "exit code", result)
    check(#result.requests == 2, #result.requests .. " requests", result)
    check(result.patterns[1].inputs[1].size == 1, "slot 1 untouched", result)
    check(result.patterns[2].inputs[1].size == 22 and result.patterns[3].inputs[1].size == 22, "slots 2 and 3", result)

    local single = run({"run", "extruder", "-S", "1,3"}, {patterns = patterns, replies = {reply(), reply()}})
    check(#single.requests == 2 and single.patterns[2].inputs[1].size == 1, "1,3 skips 2", single)

    for _, bad in ipairs({"0", "37", "5-2", "a", "1,,x"}) do
        local refused = run({"run", "extruder", "--slots", bad}, {patterns = patterns})
        check(refused.exit == 1 and refused.connections == 0, "--slots " .. bad .. " accepted", refused)
        check(refused.text:find("--slots must be slot numbers", 1, true), "--slots " .. bad .. ": message", refused)
    end
end)

test("list shows the machines", function()
    local result = run({"list"}, {})
    check(result.exit == 0, "exit code", result)
    check(result.text:find("extruder%s+%-> Industrial Extrusion Machine"), "extruder listed", result)
end)

test("machines.lua entries are complete", function()
    package.loaded.machines = nil
    local machines = require("machines")
    local count = 0
    for name, machine in pairs(machines) do
        count = count + 1
        check(type(machine.id) == "string" and machine.id ~= "", name .. ": id")
        check(type(machine.recipes) == "table" and #machine.recipes > 0, name .. ": recipes")
        -- The Forge of the Gods and the Neutron Activator do not run on hatch power.
        local unpowered = machine.id:find("^Helio") or machine.id == "Neutron Activator"
        check(unpowered or type(machine.voltage) == "number" or type(machine.energyUsage) == "number", name .. ": power")
        for _, map in ipairs(machine.recipes) do check(type(map) == "string", name .. ": recipe map name") end
        check(json.encode(machine) ~= nil, name .. ": encodable")
    end
    check(count > 30, "only " .. count .. " machines")
end)

for _, case in ipairs(tests) do
    local ok, problem = pcall(case.body)
    if ok then
        realPrint("ok    " .. case.name)
    else
        failures = failures + 1
        realPrint("FAIL  " .. case.name .. "\n      " .. tostring(problem):gsub("\n", "\n      "))
    end
end
realPrint(string.format("%d tests, %d failed", #tests, failures))
realExit(failures == 0 and 0 or 1)
