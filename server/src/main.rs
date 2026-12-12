use {
    recipe_optimizer::{
        log,
        model::{Library, RecipeDatabase},
        server,
    },
    std::{path::PathBuf, process::ExitCode},
};

const USAGE: &str = "\
Usage:
  recipe-optimizer [--port <port>] [--recipes <dir>] [--max-versions <n>] [--max-connections <n>]
                   [--request-log <file>] [--verbose]
      Serve optimization requests. Recipes are read from <dir>/recipes-<version>.json (default: recipes);
      at most <n> versions stay loaded (default 2, about 70 MB each) and at most <n> clients are
      served at once (default 32). --request-log appends one CSV line per request to <file>,
      moving it to <file>.1 at 64 MB;
      --verbose also prints every request in full.
  recipe-optimizer convert <recex-export.json> <recipes-version.json>
      Keep only the GregTech and smelting recipes of a RecEx export.";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = match arguments.first().map(String::as_str) {
        Some("convert") => convert(&arguments[1..]),
        Some("-h" | "--help") => {
            println!("{USAGE}");
            Ok(())
        }
        _ => serve(&arguments),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn serve(arguments: &[String]) -> Result<(), String> {
    let mut options = server::Options {
        port: 3939,
        verbose: false,
        max_connections: 32,
        request_log: None,
    };
    let mut max_versions = 2;
    let mut recipes = PathBuf::from("recipes");
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--port" => {
                let port = arguments.next().ok_or("--port needs a value")?;
                options.port = port.parse().map_err(|_| format!("invalid port '{port}'"))?;
            }
            "--recipes" => {
                recipes = arguments
                    .next()
                    .ok_or("--recipes needs a directory")?
                    .into()
            }
            "--max-versions" => max_versions = count(arguments.next(), "--max-versions")?,
            "--max-connections" => {
                options.max_connections = count(arguments.next(), "--max-connections")?
            }
            "--request-log" => {
                let path = arguments.next().ok_or("--request-log needs a file")?;
                let log = log::RequestLog::open(path.as_ref(), log::DEFAULT_MAX_BYTES)
                    .map_err(|error| format!("cannot open request log '{path}': {error}"))?;
                options.request_log = Some(log);
            }
            "--verbose" => options.verbose = true,
            other => return Err(format!("unknown argument '{other}'\n{USAGE}")),
        }
    }
    if !recipes.is_dir() {
        return Err(format!(
            "recipe directory '{}' not found",
            recipes.display()
        ));
    }
    server::run(Library::new(recipes, max_versions), options)
        .map_err(|error| format!("server failed: {error}"))
}

/// A positive number given to option `name`.
fn count(value: Option<&String>, name: &str) -> Result<usize, String> {
    let value = value.ok_or(format!("{name} needs a value"))?;
    match value.parse() {
        Ok(count) if count > 0 => Ok(count),
        _ => Err(format!("{name} must be a positive number, not '{value}'")),
    }
}

fn convert(arguments: &[String]) -> Result<(), String> {
    let [input, output] = arguments else {
        return Err(USAGE.to_string());
    };
    let database = RecipeDatabase::load(input.as_ref())?;
    database.save(output.as_ref())?;
    println!("Wrote {output}: {database}");
    Ok(())
}
