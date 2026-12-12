# Installation Steps
1. Prepare the Hardware:
   - Use a **Computer Case** that supports an **Internet Card**.
   - Set up an **Interface** with **Pattern Capacity Cards** containing the patterns to be optimized.
   - Place an **Adapter** with a **Database** next to the Interface.
   - Ensure everything is configured as shown in the image below.
2. Download the script:
   - `wget https://raw.githubusercontent.com/Vlamonster/pattern-optimizer/refs/heads/master/client/optimize.lua`
3. Run the script once to download dependencies & config:
   - `optimize -h`
4. Configure machines.lua as needed.
5. Start Optimizing:
   - `optimize list` to show available machines
   - `optimize run [-q] [-b] [-s] [-r] [-t <ticks>] [-m <multiplier>] [-S <slots>] [-h] <machine>`
     - `-q, --quiet`      → Suppress all output except for errors.
     - `-b, --batch`      → Run for approximately 127 ticks, unless the recipe requires more time.
     - `-t, --ticks`      → Run for approximately <ticks> ticks, unless the recipe requires more time.
     - `-m, --multiplier` → Generate a pattern for <multiplier> times the base recipe without optimizing.
     - `-S, --slots`      → Only optimize these interface slots, e.g. `3`, `10,12` or `10-12`; other patterns are not touched.
     - `-s, --skip`       → Skip patterning non-consumed items.
     - `-r, --restore`    → Restores missing outputs.
     - `-h, --help`       → Show help information.

# Example Setup
<img src="setup.png" width="600">

# Machines
Set each machine up in `machines.lua`: `voltage` is the energy hatch voltage, plus `hatches` when there is more than
one and `amperage` for multi-amp hatches. The old `energyUsage` still works, as one hatch of that voltage.
`inputSlots` and `fluidCapacity` keep a pattern small enough to fit the input bus and hatches.

Patterns follow the GregTech logic of the selected pack version (`VERSION` in `optimize.lua`): every GTNH release from
2.7.0 to 2.9.2 is supported.

If a slot fails, the client prints why and carries on with the other slots.

To run your own server, see [server/README.md](server/README.md).
