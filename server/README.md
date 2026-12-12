# Pattern optimizer server
The Rust server that the OpenComputers client (`../client/`) asks for optimized patterns.

## How it optimizes
The optimizer follows the GregTech of the requested pack: 5.09.50 for GTNH 2.7, 5.09.51 for 2.8 and 5.09.54 for 2.9
(`src/gt.rs`, machines in `src/machines/`). That covers parallels, amperage and voltage overclocks, heat overclocks and
discounts, and extra parallels when overclocks push a recipe below one tick. Machines added in 2.9 are refused for
older packs. It sizes a pattern as a whole number of machine runs
close to the requested ticks (`-t`, default 20). For the Fluid Shaper and the Industrial Centrifuge it assumes they
have fully spun up. The Industrial Arc Furnace (electrodes) is not supported yet, and the Forge of the Gods modules
still use the formulas from before 2.9.

## Layout
- `client/`: the OpenComputers scripts (`optimize.lua`, `machines.lua` and their libraries).
- `server/`: this server. Its recipe files are release downloads: `./fetch-recipes.sh` puts them in `recipes/`.

## Errors
Every failure comes back from the server as `{"error": "<message>", "code": "<kind>"}`, e.g. `recipe_not_found`,
`not_enough_energy` or `empty_pattern`; the connection stays open for the next pattern. The client reports each failed
slot with that message, keeps going with the other slots and ends with a summary (exit code 1 when a slot failed).

## Running the server
```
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

## Tests and benchmarks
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
## Recipe files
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
sha256sum recipes/recipes-<version>.json   ## add this line to recipes.sha256
```
Then publish `recipes-<version>.json.xz` as a release tagged `recipes-<version>`.
