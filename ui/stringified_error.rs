// aux-build:arg_value.rs
#![allow(dead_code, unused_variables)]

extern crate arg_value;

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::str::FromStr;
use std::sync::Mutex;
use std::thread::JoinHandle;

use arg_value::{FromArgValue, NormalizeArg, ParsePort};

fn start_capture(path: &str) -> Result<fs::File, String> {
    let writer = fs::File::create(path)
        .map_err(|e| format!("could not start the capture writer at {path}: {e}"))?;
    Ok(writer)
}

fn parse_count(text: &str) -> Result<u32, String> {
    text.parse::<u32>().map_err(|e| e.to_string())
}

fn read_settings(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| {
        format!("could not read the settings file at {path} while starting the service: {e}")
    })
}

struct Port(u16);

// `FromStr` names its error `Self::Err`, so the impl chose `String` itself.
impl FromStr for Port {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        value
            .parse()
            .map(Port)
            .map_err(|e| format!("invalid port {value}: {e}"))
    }
}

// A local trait that fixes `String` was the author's own choice.
trait FromFlag: Sized {
    fn from_flag(value: &str) -> Result<Self, String>;
}

struct Width(u32);

impl FromFlag for Width {
    fn from_flag(value: &str) -> Result<Self, String> {
        value
            .parse()
            .map(Width)
            .map_err(|e| format!("invalid width {value}: {e}"))
    }
}

struct Verbose(bool);

impl FromFlag for Verbose {
    fn from_flag(value: &str) -> Result<Self, String> {
        Ok(Verbose(value == "on"))
    }
}

struct ArgPort(u16);

// The trait comes from another crate and fixes `String`, so the impl has no
// other choice.
impl FromArgValue for ArgPort {
    fn from_arg_value(value: &str) -> Result<Self, String> {
        value
            .parse()
            .map(ArgPort)
            .map_err(|e| format!("invalid port {value}: {e}"))
    }
}

impl NormalizeArg for ArgPort {
    type Err = String;

    fn normalize(value: &str) -> Result<String, Self::Err> {
        value
            .parse::<u16>()
            .map(|port| port.to_string())
            .map_err(|error| error.to_string())
    }
}

impl ParsePort for ArgPort {
    const PARSE: fn(&str) -> Result<u16, String> =
        |value| value.parse::<u16>().map_err(|error| error.to_string());

    fn parse_optional(value: &str) -> Option<Result<u16, String>> {
        Some(value.parse::<u16>().map_err(|error| error.to_string()))
    }
}

fn entries(state: &Mutex<HashMap<String, u32>>) -> Result<usize, String> {
    let map = state.lock().map_err(|e| format!("lock poisoned: {e}"))?;
    Ok(map.len())
}

fn wait(handle: JoinHandle<u32>) -> Result<u32, String> {
    handle.join().map_err(|e| format!("worker panicked: {e:?}"))
}

fn file_name(os: OsString) -> Result<String, String> {
    os.into_string()
        .map_err(|s| format!("non-UTF-8 name: {s:?}"))
}

fn key(bytes: Vec<u8>) -> Result<[u8; 32], String> {
    <[u8; 32]>::try_from(bytes).map_err(|v| format!("want 32 bytes, got {}", v.len()))
}

fn parse_level(text: &str) -> Result<u8, String> {
    text.parse::<u8>().map_err(|_| "bad level".to_string())
}

fn parse_retries(text: &str) -> Result<u8, String> {
    text.parse::<u8>()
        .map_err(|e| format!("retries must be a small number"))
}

fn generic_error<E: std::error::Error>(parsed: Result<u16, E>) -> Result<u16, String> {
    parsed.map_err(|error| error.to_string())
}

fn static_error<E: std::error::Error + 'static>(parsed: Result<u16, E>) -> Result<u16, String> {
    parsed.map_err(|error| error.to_string())
}

fn borrowed_error(parsed: Result<u16, &std::num::ParseIntError>) -> Result<u16, String> {
    parsed.map_err(|error| error.to_string())
}

fn static_reference(parsed: Result<u16, &'static std::num::ParseIntError>) -> Result<u16, String> {
    parsed.map_err(|error| error.to_string())
}

trait PortReader {
    fn read(&self) -> Result<u16, &'static std::num::ParseIntError>;
}

fn read_port(reader: &impl PortReader) -> Result<u16, String> {
    reader.read().map_err(|error| error.to_string())
}

fn read(value: &str) -> Result<u16, impl std::error::Error + 'static> {
    value.parse::<u16>()
}

fn opaque_static_error(value: &str) -> Result<u16, String> {
    read(value).map_err(|error| error.to_string())
}

fn borrowed_failure(error: &std::num::ParseIntError) -> Result<u16, impl std::error::Error + '_> {
    Err(error)
}

fn opaque_borrowed_error(error: &std::num::ParseIntError) -> Result<u16, String> {
    borrowed_failure(error).map_err(|error| error.to_string())
}

fn main() {}
