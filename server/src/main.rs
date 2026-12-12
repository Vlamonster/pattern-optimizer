mod error;
mod gt;
mod machines;
mod model;
mod optimize;
mod request;
mod server;

use {
    model::{Library, RecipeDatabase},
    std::{path::PathBuf, process::ExitCode},
};

const USAGE: &str = "\
Usage:
  recipe-optimizer [--port <port>] [--recipes <dir>] [--verbose]
      Serve optimization requests. Recipes are read from <dir>/recipes-<version>.json (default: recipes).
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
    };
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
    server::run(Library::new(recipes), options).map_err(|error| format!("server failed: {error}"))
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
