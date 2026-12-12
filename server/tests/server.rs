//! The real server on a free port, against the recipe fixture.

use {
    recipe_optimizer::{
        log::RequestLog,
        model::Library,
        server::{self, Options},
    },
    serde_json::{Value, json},
    std::{
        io::{BufRead, BufReader, Read, Write},
        net::{TcpListener, TcpStream},
        path::{Path, PathBuf},
        thread,
        time::Duration,
    },
};

const METAITEM: &str = "gregtech:gt.metaitem.01";

struct Server {
    port: u16,
    log: PathBuf,
}

fn start(name: &str, max_connections: usize) -> Server {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let log = std::env::temp_dir().join(format!(
        "recipe-optimizer-it-{name}-{}.csv",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&log);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let options = Options {
        port,
        verbose: false,
        max_connections,
        request_log: Some(RequestLog::open(&log, 1 << 20).unwrap()),
    };
    thread::spawn(move || server::serve_on(listener, Library::new(fixtures, 1), options));
    Server { port, log }
}

struct Client {
    writer: TcpStream,
    reader: BufReader<TcpStream>,
}

impl Client {
    fn connect(server: &Server) -> Client {
        let stream = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(30)))
            .unwrap();
        Client {
            reader: BufReader::new(stream.try_clone().unwrap()),
            writer: stream,
        }
    }

    fn send_raw(&mut self, text: &str) -> Option<Value> {
        self.writer.write_all(text.as_bytes()).ok()?;
        let mut line = String::new();
        match self.reader.read_line(&mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(serde_json::from_str(&line).expect("a JSON line")),
        }
    }

    fn send(&mut self, request: &Value) -> Value {
        self.send_raw(&request.to_string()).expect("an answer")
    }
}

fn item(id: &str, damage: u64) -> Value {
    json!({ "label": id, "name": id, "damage": damage, "maxSize": 64 })
}

fn extruder() -> Value {
    json!({
        "version": "test", "ticks": 20,
        "machine": { "id": "Industrial Extrusion Machine", "recipes": ["Extruder"], "voltage": 2048 },
        "inputs": [item(METAITEM, 11305), item(METAITEM, 32351)],
        "outputs": [item(METAITEM, 23305)],
    })
}

#[test]
fn answers_patterns_and_errors_on_one_connection() {
    let server = start("answers", 8);
    let mut client = Client::connect(&server);

    let answer = client.send(&extruder());
    assert_eq!(answer["multiplier"], 17);
    assert_eq!(answer["parallel"], 17);
    assert_eq!(answer["duration"], 18);
    assert_eq!(answer["inputs"][0]["amount"], 17);
    assert_eq!(answer["outputs"][0]["amount"], 34);

    let mut unknown_version = extruder();
    unknown_version["version"] = json!("9.9");
    let answer = client.send(&unknown_version);
    assert_eq!(answer["code"], "unknown_version");
    assert!(
        answer["error"].as_str().unwrap().contains("test"),
        "lists the available versions"
    );

    let mut unknown_machine = extruder();
    unknown_machine["machine"]["id"] = json!("Fancy Machine");
    assert_eq!(client.send(&unknown_machine)["code"], "unknown_machine");

    let mut no_recipe = extruder();
    no_recipe["inputs"] = json!([item("minecraft:dirt", 0)]);
    assert_eq!(client.send(&no_recipe)["code"], "recipe_not_found");

    let mut empty = extruder();
    empty["outputs"] = json!([]);
    assert_eq!(client.send(&empty)["code"], "empty_pattern");

    let mut weak = extruder();
    weak["machine"]["voltage"] = json!(32);
    assert!(matches!(
        client.send(&weak)["code"].as_str(),
        Some("voltage_too_low" | "not_enough_energy")
    ));

    let mut invalid = extruder();
    invalid["machine"]["width"] = json!(1_000_000_000u64);
    assert_eq!(client.send(&invalid)["code"], "invalid_request");

    assert_eq!(
        client.send(&json!({ "version": "test" }))["code"],
        "invalid_request"
    );

    // Several requests in one write, as a client may send them.
    let two = format!("{}{}", extruder(), extruder());
    assert_eq!(client.send_raw(&two).unwrap()["multiplier"], 17);
    let mut line = String::new();
    client.reader.read_line(&mut line).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&line).unwrap()["multiplier"],
        17
    );

    // Still usable after all the errors.
    assert_eq!(client.send(&extruder())["multiplier"], 17);
}

#[test]
fn invalid_json_is_answered_then_closed() {
    let server = start("json", 8);
    let mut client = Client::connect(&server);
    let answer = client.send_raw("{nope").unwrap();
    assert_eq!(answer["code"], "invalid_request");
    assert!(
        client.send_raw(&extruder().to_string()).is_none(),
        "connection closed"
    );
}

#[test]
fn oversized_requests_are_refused() {
    let server = start("large", 8);
    let mut client = Client::connect(&server);
    let huge = format!("{{\"version\": \"{}\"}}", "x".repeat(2 << 20));
    let answer = client.send_raw(&huge).unwrap();
    assert_eq!(answer["code"], "invalid_request");
    assert!(answer["error"].as_str().unwrap().contains("larger than"));
}

#[test]
fn connections_beyond_the_limit_are_told_to_wait() {
    let server = start("busy", 2);
    let mut first = Client::connect(&server);
    let _second = Client::connect(&server);
    assert_eq!(
        first.send(&extruder())["multiplier"],
        17,
        "both connections are being served"
    );

    let mut third = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
    third
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let mut answer = String::new();
    third.read_to_string(&mut answer).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&answer).unwrap()["code"],
        "busy"
    );

    drop(first);
    thread::sleep(Duration::from_millis(200));
    let mut fourth = Client::connect(&server);
    assert_eq!(
        fourth.send(&extruder())["multiplier"],
        17,
        "a freed slot is reused"
    );
}

#[test]
fn every_request_is_logged() {
    let server = start("log", 8);
    let mut client = Client::connect(&server);
    client.send(&extruder());
    let mut unknown = extruder();
    unknown["machine"]["id"] = json!("Fancy \"Machine\"\n");
    client.send(&unknown);
    drop(client);

    let log = std::fs::read_to_string(&server.log).unwrap();
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 3, "{log}");
    assert!(lines[0].starts_with("time,request,client"));
    assert!(
        lines[1].contains(",1,\"127.0.0.1\",\"test\",\"Industrial Extrusion Machine\",ok,17,18,"),
        "{}",
        lines[1]
    );
    assert!(
        lines[2].contains(",2,") && lines[2].contains("unknown_machine"),
        "{}",
        lines[2]
    );
}

#[test]
fn request_numbers_continue_after_a_restart() {
    let first = start("restart", 8);
    let mut client = Client::connect(&first);
    client.send(&extruder());
    client.send(&extruder());
    drop(client);

    // A second server on the same request log carries on counting.
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let options = Options {
        port,
        verbose: false,
        max_connections: 8,
        request_log: Some(RequestLog::open(&first.log, 1 << 20).unwrap()),
    };
    thread::spawn(move || server::serve_on(listener, Library::new(fixtures, 1), options));
    let second = Server {
        port,
        log: first.log.clone(),
    };
    Client::connect(&second).send(&extruder());

    let log = std::fs::read_to_string(&first.log).unwrap();
    assert!(log.lines().last().unwrap().contains(",3,"), "{log}");
}
