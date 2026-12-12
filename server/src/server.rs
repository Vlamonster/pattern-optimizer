//! The TCP server: one JSON request per pattern in, one JSON line per pattern out.

use {
    crate::{
        error::Error,
        log::{Entry, RequestLog, field, printable},
        model::Library,
        optimize::{self, OptimizedPattern},
        request::OptimizationRequest,
    },
    serde_json::{Deserializer, Value, json},
    std::{
        io::{self, BufReader, Read, Write},
        net::{Shutdown, TcpListener, TcpStream},
        panic::{self, AssertUnwindSafe},
        sync::{
            Arc,
            atomic::{AtomicU64, AtomicUsize, Ordering},
        },
        thread,
        time::{Duration, Instant},
    },
};

/// Largest request accepted, in bytes. A pattern request is a few kilobytes.
const MAX_REQUEST_BYTES: usize = 1 << 20;
/// A connection that sends nothing for this long is closed.
const IDLE_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// A client that does not take its answer within this time is disconnected.
const WRITE_TIMEOUT: Duration = Duration::from_secs(30);

/// How the server runs; see the command line help.
pub struct Options {
    pub port: u16,
    /// Also print every request in full.
    pub verbose: bool,
    /// Connections served at the same time; further clients are told to retry later.
    pub max_connections: usize,
    /// Where to append one CSV line per request.
    pub request_log: Option<RequestLog>,
}

/// What every connection shares.
struct Shared {
    library: Library,
    verbose: bool,
    request_log: Option<RequestLog>,
    /// Requests answered: since the server started, or in total when there is a request log.
    requests: AtomicU64,
}

/// Serves clients on `options.port` of every interface until the listener fails.
pub fn run(library: Library, options: Options) -> io::Result<()> {
    let listener = TcpListener::bind(("0.0.0.0", options.port))?;
    serve_on(listener, library, options)
}

/// Serves clients of `listener` until it fails; `options.port` is only used in the start-up line.
pub fn serve_on(listener: TcpListener, library: Library, options: Options) -> io::Result<()> {
    crate::log!(
        "listening on port {}; recipe versions: {}",
        options.port,
        library.versions().join(", ")
    );

    // With a request log the count goes on from its last line, so it is the total over all runs.
    let previous = options
        .request_log
        .as_ref()
        .map_or(0, RequestLog::last_number);
    if previous > 0 {
        crate::log!("{previous} requests answered before this start");
    }
    let shared = Arc::new(Shared {
        library,
        verbose: options.verbose,
        request_log: options.request_log,
        requests: AtomicU64::new(previous),
    });
    let connections = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        let mut stream = match stream {
            Ok(stream) => stream,
            Err(error) => {
                crate::log!("connection failed: {error}");
                continue;
            }
        };
        // The IP alone: the port changes with every connection and says nothing.
        let client = stream.peer_addr().map_or_else(
            |_| "unknown".to_string(),
            |address| address.ip().to_string(),
        );

        let Some(slot) = ConnectionSlot::take(&connections, options.max_connections) else {
            crate::log!(
                "{client} refused: {} connections open",
                options.max_connections
            );
            refuse(&mut stream, &Error::Busy(options.max_connections));
            continue;
        };
        let shared = Arc::clone(&shared);
        let spawned = thread::Builder::new().name(client.clone()).spawn(move || {
            let _slot = slot;
            if let Err(error) = serve(stream, &shared, &client) {
                crate::log!("{client} connection lost: {error}");
            }
        });
        if let Err(error) = spawned {
            // The slot was moved into the closure and is released when the closure is dropped.
            crate::log!("could not start a thread for a client: {error}");
        }
    }
    Ok(())
}

/// Answers a connection that will not be served, without blocking the accept loop for long.
fn refuse(stream: &mut TcpStream, error: &Error) {
    let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
    let _ = respond(stream, &error_response(error));
    let _ = stream.shutdown(Shutdown::Write);
    // Closing with unread data makes the OS reset the connection, which can discard the answer before the
    // client reads it; read what has arrived so far first.
    let _ = stream.set_read_timeout(Some(Duration::from_millis(100)));
    let mut buffer = [0; 4096];
    for _ in 0..16 {
        if !matches!(stream.read(&mut buffer), Ok(read) if read > 0) {
            break;
        }
    }
}

/// One of the limited connection slots; given back when dropped.
struct ConnectionSlot(Arc<AtomicUsize>);

impl ConnectionSlot {
    fn take(connections: &Arc<AtomicUsize>, max: usize) -> Option<ConnectionSlot> {
        connections
            .try_update(Ordering::AcqRel, Ordering::Acquire, |open| {
                (open < max).then_some(open + 1)
            })
            .ok()
            .map(|_| ConnectionSlot(Arc::clone(connections)))
    }
}

impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Counts the bytes of the current request and fails the read once it is too large.
struct Limited<R> {
    inner: R,
    used: Arc<AtomicUsize>,
}

impl<R: Read> Read for Limited<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let used = self.used.load(Ordering::Relaxed);
        if used >= MAX_REQUEST_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "request too large",
            ));
        }
        let room = (MAX_REQUEST_BYTES - used).min(buffer.len());
        let read = self.inner.read(&mut buffer[..room])?;
        self.used.fetch_add(read, Ordering::Relaxed);
        Ok(read)
    }
}

/// Answers requests until the client disconnects, goes quiet or sends something that is not JSON.
fn serve(stream: TcpStream, shared: &Shared, client: &str) -> io::Result<()> {
    stream.set_read_timeout(Some(IDLE_TIMEOUT))?;
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    let mut writer = stream.try_clone()?;
    let used = Arc::new(AtomicUsize::new(0));
    let reader = Limited {
        inner: BufReader::new(stream),
        used: Arc::clone(&used),
    };
    for request in Deserializer::from_reader(reader).into_iter::<Value>() {
        let too_large = used.load(Ordering::Relaxed) >= MAX_REQUEST_BYTES;
        used.store(0, Ordering::Relaxed);
        let started = Instant::now();
        let error = match request {
            Ok(request) => {
                let response = answer(request, shared, client, started);
                respond(&mut writer, &response)?;
                continue;
            }
            Err(_) if too_large => {
                Error::InvalidRequest(format!("request larger than {MAX_REQUEST_BYTES} bytes"))
            }
            Err(error) if error.is_eof() || error.is_io() => return Ok(()),
            Err(error) => Error::InvalidRequest(error.to_string()),
        };
        // The stream cannot be resynchronised after a syntax error, so answer and hang up.
        record(shared, client, None, Err(&error), started);
        respond(&mut writer, &error_response(&error))?;
        return Ok(());
    }
    Ok(())
}

fn answer(request: Value, shared: &Shared, client: &str, started: Instant) -> Value {
    let request = match serde_json::from_value::<OptimizationRequest>(request) {
        Ok(request) => request,
        Err(error) => {
            let error = Error::InvalidRequest(error.to_string());
            record(shared, client, None, Err(&error), started);
            return error_response(&error);
        }
    };
    // A panic is a bug, but the client still gets an answer and the connection stays usable.
    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        request.validate()?;
        if shared.verbose {
            crate::log!(
                "{client} request:\n{}",
                printable_lines(&request.to_string())
            );
        }
        optimize(&request, &shared.library)
    }))
    .unwrap_or_else(|panic| {
        let reason = panic
            .downcast_ref::<&str>()
            .map(ToString::to_string)
            .or_else(|| panic.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic".to_string());
        Err(Error::Internal(reason))
    });

    record(shared, client, Some(&request), result.as_ref(), started);
    match result {
        Ok(pattern) => serde_json::to_value(pattern)
            .unwrap_or_else(|error| error_response(&Error::Internal(error.to_string()))),
        Err(error) => error_response(&error),
    }
}

/// Logs one answered request: a line on stdout and, when enabled, a line in the request log.
fn record(
    shared: &Shared,
    client: &str,
    request: Option<&OptimizationRequest>,
    result: Result<&OptimizedPattern, &Error>,
    started: Instant,
) {
    let number = shared.requests.fetch_add(1, Ordering::Relaxed) + 1;
    let version = request.map_or("-", |request| request.version.as_str());
    let machine = request.map_or("-", |request| request.machine.id.as_str());
    let milliseconds = started.elapsed().as_millis();
    let outcome = match result {
        Ok(pattern) => format!(
            "ok x{} in {}t ({} per run)",
            pattern.multiplier, pattern.duration, pattern.parallel
        ),
        Err(error) => format!("{}: {}", error.code(), error),
    };
    crate::log!(
        "#{number} {client} {} \"{}\" {} [{milliseconds} ms]",
        field(version),
        field(machine),
        field(&outcome)
    );
    if let Some(log) = &shared.request_log {
        log.write(&Entry {
            number,
            client,
            version,
            machine,
            result: result.map_or_else(|error| error.code(), |_| "ok"),
            multiplier: result.ok().map(|pattern| pattern.multiplier),
            ticks: result.ok().map(|pattern| pattern.duration),
            milliseconds,
        });
    }
}

/// Like [`printable`], keeping line breaks.
fn printable_lines(text: &str) -> String {
    text.lines().map(printable).collect::<Vec<_>>().join("\n")
}

/// `{"error": message, "code": kind}`; old clients only read `error`.
fn error_response(error: &Error) -> Value {
    json!({ "error": error.to_string(), "code": error.code() })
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
