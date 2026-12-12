//! The command line, through the built binary.

use std::{
    path::Path,
    process::{Command, Output},
};

fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_recipe-optimizer"))
        .args(arguments)
        .output()
        .expect("the binary runs")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn help() {
    let output = run(&["--help"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("convert"));
}

#[test]
fn bad_arguments_fail_with_a_message() {
    for (arguments, message) in [
        (&["--port", "nope"][..], "invalid port"),
        (&["--port"][..], "--port needs a value"),
        (&["--max-versions", "0"][..], "positive number"),
        (&["--max-connections", "-1"][..], "positive number"),
        (&["--frobnicate"][..], "unknown argument"),
        (&["--recipes", "does-not-exist"][..], "not found"),
        (&["convert", "only-one"][..], "Usage"),
        (&["convert", "missing.json", "out.json"][..], "missing.json"),
    ] {
        let output = run(arguments);
        assert!(!output.status.success(), "{arguments:?} succeeded");
        assert!(
            stderr(&output).contains(message),
            "{arguments:?}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn convert_round_trips() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/recipes-test.json");
    let directory =
        std::env::temp_dir().join(format!("recipe-optimizer-cli-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let first = directory.join("first.json");
    let second = directory.join("second.json");

    let output = run(&[
        "convert",
        fixture.to_str().unwrap(),
        first.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .contains("6 recipe maps with 10 recipes, 1 smelting recipes")
    );

    let output = run(&["convert", first.to_str().unwrap(), second.to_str().unwrap()]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        std::fs::read(&first).unwrap(),
        std::fs::read(&second).unwrap()
    );
    std::fs::remove_dir_all(&directory).unwrap();
}
