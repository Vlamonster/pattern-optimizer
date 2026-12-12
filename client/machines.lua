-- Tier constants
local ULV =  0
local  LV =  1
local  MV =  2
local  HV =  3
local  EV =  4
local  IV =  5
local LuV =  6
local ZPM =  7
local  UV =  8
local UHV =  9
local UEV = 10
local UIV = 11
local UMV = 12
local UXV = 13
local MAX = 14

-- Coil constants
local Cupronickel       =  1
local Kanthal           =  2
local Nichrome          =  3
local TPVAlloy          =  4
local HSSG              =  5
local HSSS              =  6
local Naquadah          =  7
local NaquadahAlloy     =  8
local Trinium           =  9
local ElectrumFlux      = 10 -- Do not confuse with FluxedElectum Item Pipe Casing
local AwakenedDraconium = 11
local Infinity          = 12
local Hypogen           = 13
local Eternal           = 14

-- Pipe Casing constants
local Bronze        = 1
local Steel         = 2
local Titanium      = 3
local TungstenSteel = 4

-- Item Pipe Casing constants
local Tin            = 1
local Brass          = 2
local Electrum       = 3
local Platinum       = 4
local Osmium         = 5
local Quantium       = 6
local FluxedElectrum = 7 -- Do not confuse with ElectrumFlux Coil
local BlackPlutonium = 8

-- Voltage constants indexed by tier
local EU = {
    [ULV] =          8, --             8
    [LV]  =         32, --            32
    [MV]  =        128, --           128
    [HV]  =        512, --           512
    [EV]  =       2048, --         2,048
    [IV]  =       8192, --         8,192
    [LuV] =      32768, --        32,768
    [ZPM] =     131072, --       131,072
    [UV]  =     524288, --       524,288
    [UHV] =    2097152, --     2,097,152
    [UEV] =    8388608, --     8,388,608
    [UIV] =   33554432, --    33,554,432
    [UMV] =  134217728, --   134,217,728
    [UXV] =  536870912, --   536,870,912
    [MAX] = 2147483648, -- 2,147,483,648
}

-- Fluid Hatch constants indexed by tier
local HATCH = {
    [ULV] =      8000, --       8,000
    [LV]  =     16000, --      16,000
    [MV]  =     32000, --      32,000
    [HV]  =     64000, --      64,000
    [EV]  =    128000, --     128,000
    [IV]  =    256000, --     256,000
    [LuV] =    512000, --     512,000
    [ZPM] =   1024000, --   1,024,000
    [UV]  =   2048000, --   2,048,000
    [UHV] =   4096000, --   4,096,000
    [UEV] =   8192000, --   8,192,000
    [UIV] =  16384000, --  16,384,000
    [UMV] =  32768000, --  32,768,000
    [UXV] =  65536000, --  65,536,000
    [MAX] = 131072000, -- 131,072,000
}

local K = 1000     -- Thousand
local M = 1000 * K -- Million
local G = 1000 * M -- Billion
local T = 1000 * G -- Trillion

local INF = (1 << 63) - 1 -- Infinity

-- Upgrades for Gorge
local upgrades = {
    START = true,
    IGCC = true,
    GISS = true,
    SA = true,
    REC = true,
    CTCDD = true,
    SEFCP = true,
    TCT = false,
    GGEBE = false,
    TPTP = false,
    CNTI = true,
    EPEC = false,
    IMKG = false,
    DoP = false,
    NDPE = true,
    PoS = false,
    DoR = false,
    NGMS = true,
    PA = false,
    CD = false,
    TSE = false,
    TSE = false,
    TBF = false,
    EE = false,
    END = false,
}

-- Power: voltage is the voltage of the energy hatches. With more than one hatch, set hatches (GregTech
-- adds their voltages up for the parallel count); amperage defaults to 1 for a single hatch and 2 per hatch
-- otherwise, set it for multi-amp hatches.
--     voltage = EU[EV], hatches = 2,             -- two 2A EV hatches
--     voltage = EU[IV], amperage = 16,           -- one 16A IV hatch
-- Pattern limits, so the pattern fits the machine's input:
--     inputSlots = 16,                           -- item slots of the input bus (an IV bus has 16)
--     fluidCapacity = HATCH[EV],                 -- capacity per fluid of the input hatches
-- Old controllers that GTNH 2.9 replaced keep their old numbers, often under the same name as the new
-- machine. Mark them with legacy = true, e.g. an old Industrial Extrusion Machine:
--     ["extruder_old"] = {id = "Industrial Extrusion Machine", legacy = true, recipes = {"Extruder"}, voltage = EU[EV]},
-- Overrides of the machine's numbers: parallelsOffset, parallelsPerTier, speedModifier, energyModifier,
-- maximumOverclockTier.

local machines = {
    ["alloysmelter"] = {
        id = "Zyngen",
        recipes = {"Alloy Smelter"},
        voltage = EU[LV],
        coilTier = Cupronickel,
    },
    ["arcfurnace"] = {
        id = "High Current Industrial Arc Furnace",
        recipes = {"Arc Furnace"},
        voltage = EU[LV],
        width = 7,
    },
    ["assembler"] = {
        id = "Precise Auto-Assembler MT-3662",
        recipes = {"Assembler"},
        voltage = EU[LV],
        tier = 0, -- Imprecise = 0, Mk-I = 1, Mk-II = 2, Mk-III = 3, Mk-IV = 4
        -- machineCasingTier = EV, -- Tier of the machine casings, caps the voltage
    },
    ["autoclave"] = {
        id = "Industrial Autoclave",
        recipes = {"Autoclave"},
        voltage = EU[LV],
        coilTier = Cupronickel,
        pipeCasingTier = Bronze,
        itemPipeCasingTier = Tin,
    },
    ["bender"] = {
        id = "Industrial Bending Machine",
        recipes = {"Bending Machine"},
        voltage = EU[LV],
    },
    ["blackhole"] = {
        id = "Pseudostable Black Hole Containment Field",
        recipes = {"Neutronium Compressor", "Compressor"},
        voltage = EU[LV],
        maximumOverclockTier = ULV,
    },
    ["brewery"] = {
        id = "Big Barrel Brewery",
        recipes = {"Brewery"},
        voltage = EU[LV],
    },
    ["cal"] = {
        id = "Circuit Assembly Line",
        recipes = {"Circuit Assembly Line", "Circuit Assembler"},
        voltage = EU[LV],
    },
    ["centrifuge"] = {
        id = "Industrial Centrifuge",
        recipes = {"Multiblock Centrifuge"},
        voltage = EU[LV],
    },
    ["chembath"] = {
        id = "Industrial Chemical Bath",
        recipes = {"Chemical Bath"},
        voltage = EU[LV],
    },
    ["orewasher"] = {
        id = "Ore Washing Plant",
        recipes = {"Ore Washer", "Simple Dust Washer"},
        voltage = EU[LV],
    },
    ["coal"] = {
        id = "Component Assembly Line",
        recipes = {"Component Assembly Line"},
        voltage = EU[LV],
        tier = LV,
    },
    ["coke"] = {
        id = "Industrial Coke Oven",
        recipes = {"Industrial Coke Oven"},
        voltage = EU[LV],
        tier = 1, -- Heat Resistant = 1, Heat Proof = 2
        width = 0, -- Extra slices
        coilTier = Cupronickel,
    },
    ["compressor"] = {
        id = "Large Electric Compressor",
        recipes = {"Compressor"},
        voltage = EU[LV],
    },
    ["cryo"] = {
        id = "Cryogenic Freezer",
        recipes = {"Vacuum Freezer"},
        voltage = EU[LV],
    },
    ["cutter"] = {
        id = "Industrial Cutting Factory",
        recipes = {"Cutting Machine"},
        voltage = EU[LV],
        tier = 1, -- Sawblade: Tungsten Titanium Carbide = 1, Mysterious Crystal = 2, Neutronium = 3, Transcendent Metal = 4
    },
    ["dehydrator"] = {
        id = "Utupu-Tanuri",
        recipes = {"Multiblock Dehydrator"},
        voltage = EU[LV],
    },
    ["ebf"] = {
        id = "Blast Furnace",
        recipes = {"Blast Furnace"},
        voltage = EU[LV],
        coilTier = Cupronickel,
    },
    ["electrolyzer"] = {
        id = "Industrial Electrolyzer",
        recipes = {"Multiblock Electrolyzer"},
        voltage = EU[LV],
    },
    ["engraver"] = {
        id = "Hyper-Intensity Laser Engraver",
        recipes = {"Laser Engraver"},
        voltage = EU[LV],
        laserAmperage = 256,
        -- laserTier = UV, -- Tier of the laser source hatch, limits overclocks
    },
    ["extractor"] = {
        id = "Dissection Apparatus",
        recipes = {"Extractor"},
        voltage = EU[LV],
        itemPipeCasingTier = Tin,
    },
    ["extruder"] = {
        id = "Industrial Extrusion Machine",
        recipes = {"Extruder"},
        voltage = EU[LV],
    },
    ["fextractor"] = {
        id = "Large Fluid Extractor",
        recipes = {"Fluid Extractor"},
        voltage = EU[LV],
        solenoidTier = MV,
        coilTier = Cupronickel,
    },
    ["freezer"] = {
        id = "Vacuum Freezer",
        recipes = {"Vacuum Freezer"},
        voltage = EU[LV],
    },
    ["gorge1"] = {
        id = "Helioflare Power Forge",
        recipes = {"Blast Furnace"},
        dtr = 18, -- Dimensionally Transcendent Residue Factor
        rings = 1,
        upgrades = upgrades,
    },
    ["gorge2"] = {
        id = "Helioflux Melting Core",
        recipes = {"Helioflux Melting Core"},
        dtr = 18, -- Dimensionally Transcendent Residue Factor
        rings = 1,
        upgrades = upgrades,
    },
    ["hammer"] = {
        id = "Industrial Sledgehammer",
        recipes = {"Forge Hammer"},
        voltage = EU[LV],
        solenoidTier = MV,
    },
    ["implosion"] = {
        id = "Electric Implosion Compressor",
        recipes = {"Electric Implosion Compressor"},
        voltage = EU[LV],
        tier = 4, -- Piston tier
    },
    ["lathe"] = {
        id = "Industrial Precision Lathe",
        recipes = {"Lathe"},
        voltage = EU[LV],
        itemPipeCasingTier = Tin,
    },
    ["mabs"] = {
        id = "Mega Alloy Blast Smelter",
        recipes = {"Alloy Blast Smelter"},
        voltage = EU[LV],
        coilTier = Cupronickel,
        glassTier = HV,
    },
    ["lcr"] = {
        id = "Large Chemical Reactor",
        recipes = {"Large Chemical Reactor"},
        voltage = EU[LV],
    },
    ["macerator"] = {
        id = "Industrial Maceration Stack",
        recipes = {"Macerator"},
        voltage = EU[LV],
        tier = 1, -- No upgrade = 1, Maceration Upgrade Chip = 2
    },
    ["magnet"] = {
        id = "Magnetic Flux Exhibitor",
        recipes = {"Electromagnetic Polarizer", "Electromagnetic Separator"},
        voltage = EU[LV],
        tier = 1, -- Iron = 1, Steel = 2, Neodymium = 3, Samarium = 4, Tengam = 5
    },
    ["mcr"] = {
        id = "Mega Chemical Reactor",
        recipes = {"Large Chemical Reactor"},
        voltage = EU[LV],
    },
    ["mdt"] = {
        id = "Mega Distillation Tower",
        recipes = {"Distillation Tower", "Distillery"},
        voltage = EU[LV],
        height = 0, -- Layers above the minimum, for distillery mode
    },
    ["mebf"] = {
        id = "Mega Blast Furnace",
        recipes = {"Blast Furnace"},
        voltage = EU[LV],
        coilTier = Cupronickel,
    },
    ["mixer"] = {
        id = "Industrial Mixing Machine",
        recipes = {"Multiblock Mixer"},
        voltage = EU[LV],
        itemPipeCasingTier = Tin,
    },
    ["mvf"] = {
        id = "Mega Vacuum Freezer",
        recipes = {"Vacuum Freezer"},
        voltage = EU[LV],
        tier = 0, -- No Subspace Cooling = 0, SpaceTime = 1, Spatially Enlarged = 2, Eternity = 3
    },
    ["nactivator"] = {
        id = "Neutron Activator",
        recipes = {"Neutron Activator"},
        height = 4, -- Height is the number of Speeding Pipe Casings
    },
    ["materialpress"] = { -- Legacy GT++ press: bender and forming press in one
        id = "Industrial Material Press",
        recipes = {"Bending Machine", "Forming Press"},
        voltage = EU[LV],
    },
    ["press"] = {
        id = "Industrial Forming Press",
        recipes = {"Forming Press"},
        voltage = EU[LV],
    },
    ["sifter"] = {
        id = "Large Sifter",
        recipes = {"Sifter"},
        voltage = EU[LV],
    },
    ["smelter"] = {
        id = "Multi Smelter",
        recipes = {"Multi Smelter"},
        voltage = EU[LV],
        coilTier = Cupronickel,
    },
    ["solidifier"] = {
        id = "Fluid Shaper",
        recipes = {"Fluid Solidifier"},
        voltage = EU[LV],
        width = 0, -- The number of width expansions, min = 0, max = 6
    },
    ["thermal"] = {
        id = "Large Thermal Refinery",
        recipes = {"Thermal Centrifuge"},
        voltage = EU[LV],
        solenoidTier = MV,
        coilTier = Cupronickel,
    },
    ["volcanus"] = {
        id = "Volcanus",
        recipes = {"Blast Furnace"},
        voltage = EU[LV],
        coilTier = Cupronickel,
    },
    ["wiremill"] = {
        id = "Industrial Wire Factory",
        recipes = {"Wiremill"},
        voltage = EU[LV],
        itemPipeCasingTier = Tin,
    },
}

return machines
