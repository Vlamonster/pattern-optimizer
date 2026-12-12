//! The TCP server: one JSON request per pattern in, one JSON line per pattern out.

use {
    crate::{
        error::Error,
        model::Library,
        optimize::{self, OptimizedPattern},
        request::OptimizationRequest,
    },
    serde_json::{json, Deserializer, Value},
    std::{
        io::{self, BufReader, Write},
        net::{TcpListener, TcpStream},
        sync::Arc,
        thread,
    },
};

pub struct Options {
    pub port: u16,
    pub verbose: bool,
}

pub fn run(library: Library, options: Options) -> io::Result<()> {
    let listener = TcpListener::bind(("0.0.0.0", options.port))?;
    println!(
        "Listening on port {}; recipe versions: {}",
        options.port,
        library.versions().join(", ")
    );

    let library = Arc::new(library);
    let verbose = options.verbose;
    for stream in listener.incoming() {
        let stream = match stream {
            Ok(stream) => stream,
            Err(error) => {
                println!("Connection failed: {error}");
                continue;
            }
        };
        let library = Arc::clone(&library);
        thread::spawn(move || {
            let peer = stream.peer_addr().map_or_else(
                |_| "unknown client".to_string(),
                |address| address.to_string(),
            );
            println!("{peer}: connected");
            match serve(stream, &library, &peer, verbose) {
                Ok(()) => println!("{peer}: disconnected"),
                Err(error) => println!("{peer}: connection lost: {error}"),
            }
        });
    }
    Ok(())
}

/// Answers requests until the client disconnects or sends something that is not JSON.
fn serve(stream: TcpStream, library: &Library, peer: &str, verbose: bool) -> io::Result<()> {
    let mut writer = stream.try_clone()?;
    let requests = Deserializer::from_reader(BufReader::new(stream)).into_iter::<Value>();
    for request in requests {
        let response = match request {
            Ok(request) => answer(request, library, peer, verbose),
            Err(error) if error.is_eof() || error.is_io() => return Ok(()),
            Err(error) => {
                // The stream cannot be resynchronised after a syntax error, so answer and hang up.
                println!("{peer}: invalid JSON: {error}");
                respond(
                    &mut writer,
                    &json!({ "error": Error::InvalidRequest(error.to_string()).to_string() }),
                )?;
                return Ok(());
            }
        };
        respond(&mut writer, &response)?;
    }
    Ok(())
}

fn answer(request: Value, library: &Library, peer: &str, verbose: bool) -> Value {
    let result = serde_json::from_value::<OptimizationRequest>(request)
        .map_err(|error| Error::InvalidRequest(error.to_string()))
        .and_then(|request| {
            if verbose {
                println!("{peer}: request\n{request}");
            }
            optimize(&request, library).inspect(|pattern| {
                println!(
                    "{peer}: {} ({}): x{} in {} ticks, {} per run",
                    request.machine.id,
                    request.version,
                    pattern.multiplier,
                    pattern.duration,
                    pattern.parallel
                )
            })
        });
    match result {
        Ok(pattern) => serde_json::to_value(pattern)
            .unwrap_or_else(|error| json!({ "error": error.to_string() })),
        Err(error) => {
            println!("{peer}: {error}");
            json!({ "error": error.to_string() })
        }
    }
}

fn optimize(request: &OptimizationRequest, library: &Library) -> Result<OptimizedPattern, Error> {
    let database = library.get(&request.version)?;
    let (map, recipe) = request.query(&database)?;
    let batch = optimize::batch(request, &map, &recipe)?;
    optimize::pattern(request, &recipe, &batch)
}

fn respond(writer: &mut TcpStream, response: &Value) -> io::Result<()> {
    writer.write_all(format!("{response}\n").as_bytes())?;
    writer.flush()
}
