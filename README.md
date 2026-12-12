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

# Machines (GTNH 2.9.2)
Set the power of each machine in `machines.lua` with `voltage` (the energy hatch voltage), plus `hatches` when there is
more than one and `amperage` for multi-amp hatches. The old `energyUsage` still works, as one hatch of that voltage.
`inputSlots` and `fluidCapacity` keep a pattern small enough to fit the input bus and hatches.

The optimizer follows GregTech 5.09.54.277: parallels, amperage and voltage overclocks, heat overclocks and discounts,
and extra parallels when overclocks push a recipe below one tick. It sizes a pattern as a whole number of machine runs
close to the requested ticks (`-t`, default 20). For the Fluid Shaper and the Industrial Centrifuge it assumes they
have fully spun up. The Industrial Arc Furnace (electrodes) is not supported yet, and the Forge of the Gods modules
still use the formulas from before 2.9.

# Layout
- `client/`: the OpenComputers scripts (`optimize.lua`, `machines.lua` and their libraries).
- `server/`: the optimization server (Rust). Its recipe files are release downloads: `./fetch-recipes.sh` puts them in
  `server/recipes/`.

# Errors
Every failure comes back from the server as `{"error": "<message>", "code": "<kind>"}`, e.g. `recipe_not_found`,
`not_enough_energy` or `empty_pattern`; the connection stays open for the next pattern. The client reports each failed
slot with that message, keeps going with the other slots and ends with a summary (exit code 1 when a slot failed).

# Running the server
```
cd server
cargo build --release
target/release/recipe-optimizer [--port 3939] [--recipes recipes] [--max-versions 2] [--max-connections 32] \
    [--request-log requests.csv] [--verbose]
```
| Option | Default | Meaning |
|---|---|---|
| `--port` | 3939 | TCP port |
| `--recipes` | `recipes` | Folder with `recipes-<version>.json` |
| `--max-versions` | 2 | Recipe versions kept in memory (about 70 MB each); the least recently used is unloaded |
| `--max-connections` | 32 | Clients served at once; more get a `busy` error |
| `--request-log` | off | Appends one CSV line per request: `time,request,client,version,machine,result,multiplier,ticks,milliseconds`. At 64 MB (about 600,000 requests) the file moves to `<file>.1` and a new one starts, so it never takes more than about 128 MB. The `request` number carries on across restarts and rotations: the last line holds the total number of requests ever answered |
| `--verbose` | off | Also prints every request in full |

The server prints one timestamped line per request, e.g.
`2026-12-12T12:48:32Z #20 127.0.0.1 2.9.2 "Industrial Extrusion Machine" ok x22 in 32t (22 per run) [0 ms]`.
Requests are limited to 1 MB, names to 256 characters and every number to a sensible range; idle connections close
after 10 minutes. Log fields are cut to 200 characters, so no log line can grow large.

# Tests and benchmarks
- `cd server && cargo test --release`: unit tests for every machine, the overclock maths, pattern sizing, validation,
  the recipe library and logging; integration tests that run the real server and the command line; regression tests
  on the released recipe files (run `./fetch-recipes.sh` first) that also check every machine in
  `client/machines.lua` against the server.
- `cd client && lua5.3 tests/run.lua`: the real `optimize.lua` against mocked OpenComputers components and a scripted
  server: writing patterns, fluids, NBT, errors, invalid replies, lost connections and setup problems.
- `cd server && cargo bench`: criterion benchmarks for loading recipes and answering typical requests.

GitHub Actions runs all of this on every push and pull request (`.github/workflows/ci.yml`), together with
`cargo fmt --check`, `cargo clippy` with warnings as errors, the tests on a 32-bit target like the ARM host, a check
build for ARMv7, and a syntax check of every Lua file.
Recipes are read from `recipes/recipes-<version>.json`, each version when it is first requested. They are not in the
repository: every stable GTNH release from 2.7.0 on has its own GitHub release (`recipes-<version>`) with the file
compressed, and `recipes.sha256` lists the checksum of each. Fetch them all, or only some versions:
```
./fetch-recipes.sh
./fetch-recipes.sh 2.9.2
```

To add a pack version, export its recipes with RecEx and convert the export. RecEx's `headless-export` branch can do
this without the game: put its jar in the pack's dedicated server, start the server with `-Drecex.headless=true`, and it
exports once it is up and then stops.
```
recipe-optimizer convert RecEx-Records/<export>.json recipes/recipes-<version>.json
xz -9 -k recipes/recipes-<version>.json
sha256sum recipes/recipes-<version>.json   # add this line to recipes.sha256
```
Then publish `recipes-<version>.json.xz` as a release tagged `recipes-<version>`.
