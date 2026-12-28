//! `cargo run --release --locked` prints, for every case and library, what the
//! library did. Each pair runs in its own process, so that a crash or a hang is
//! a result and not the end of the run.

mod adapter;
mod cases;
mod libraries;

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const CATALOG: &str = include_str!("../../../catalog/review.json");
const LIMIT: Duration = Duration::from_secs(20);

/// The prototype's catalog plus `SystemMap`, which the SPEC example uses.
fn catalog() -> Value {
    let mut catalog: Value = serde_json::from_str(CATALOG).expect("catalog is JSON");
    catalog["components"]["SystemMap"] = json!({
        "type": "object",
        "properties": {
            "component": { "const": "SystemMap" },
            "flows": { "$ref": "common_types.json#/$defs/DataBinding" },
        },
        "required": ["component", "flows"],
    });
    let one_of = catalog["$defs"]["anyComponent"]["oneOf"].as_array_mut();
    one_of
        .expect("a list")
        .push(json!({ "$ref": "#/components/SystemMap" }));
    catalog
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [library, case] => child(number(library), number(case)),
        _ => parent(args.first().map(String::as_str)),
    }
}

fn number(text: &str) -> usize {
    text.parse().expect("an index")
}

fn child(library: usize, case: usize) {
    let run = libraries::LIBRARIES[library].1;
    let line = match run(&cases::all()[case].json, &catalog()) {
        Ok(what) => format!("accepts ({what})"),
        Err(why) => format!("rejects: {why}"),
    };
    let shown: String = line.chars().take(230).collect();
    let raw = if line.contains('\u{1b}') {
        " [raw ESC in message]"
    } else {
        ""
    };
    let split = if line.contains('\n') {
        " [line breaks in message]"
    } else {
        ""
    };
    print!("{}{raw}{split}", shown.replace('\n', " ").escape_debug());
}

fn parent(only: Option<&str>) {
    for (at, case) in cases::all().iter().enumerate() {
        println!("== {}", case.name);
        for (library, (name, _)) in libraries::LIBRARIES.iter().enumerate() {
            if only.is_none_or(|only| only == *name) {
                println!("  {name:13} {}", isolated(library, at));
            }
        }
    }
}

fn isolated(library: usize, case: usize) -> String {
    let started = Instant::now();
    let mut process = Command::new(std::env::current_exe().expect("own path"))
        .args([library.to_string(), case.to_string()])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("probe starts");
    while process
        .try_wait()
        .expect("probe can be waited for")
        .is_none()
    {
        if started.elapsed() > LIMIT {
            let _ = process.kill();
            let _ = process.wait();
            return format!("NO RESULT within {} s", LIMIT.as_secs());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    finished(process, started.elapsed())
}

fn finished(mut process: std::process::Child, took: Duration) -> String {
    let mut out = String::new();
    let pipe = process.stdout.as_mut().expect("piped");
    pipe.read_to_string(&mut out).expect("probe prints text");
    let status = process.wait().expect("probe ends");
    let slow = if took > Duration::from_secs(1) {
        format!(" [{:.1} s]", took.as_secs_f32())
    } else {
        String::new()
    };
    match status.success() {
        true => format!("{out}{slow}"),
        false => format!("CRASHED: {status}{slow}"),
    }
}
