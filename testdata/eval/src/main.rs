//! The bin half of the eval fixture, checked as its own crate beside the lib.

use cairnlint_eval::FromArgValue;

// eval: flag agent_lone_param
fn shout(text: &str, loud: bool) -> String {
    if loud {
        text.to_uppercase()
    } else {
        text.to_owned()
    }
}

struct Port(u16);

impl FromArgValue for Port {
    fn from_arg_value(value: &str) -> Result<Self, String> {
        value
            .parse()
            .map(Port)
            // eval: clean agent_stringified_error
            .map_err(|e| format!("invalid port {value}: {e}"))
    }
}

fn main() {
    let shouted = [shout("a", true), shout("b", true)];
    let rendered = cairnlint_eval::render("c", false);
    let port = Port::from_arg_value("8080").map(|port| port.0);
    println!("{shouted:?} {rendered} {port:?}");
}
