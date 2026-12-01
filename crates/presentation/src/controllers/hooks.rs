use std::env;
use std::io::Read;

use domain::audit::ToolEvent;
use domain::policy::Verdict;
use serde_json::Value;

use crate::composition;

const BLOCK_EXIT_CODE: i32 = 2;

fn read_event() -> Value {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    serde_json::from_str(&input).unwrap_or(Value::Null)
}

fn text(event: &Value, pointer: &str) -> Option<String> {
    event.pointer(pointer).and_then(Value::as_str).map(str::to_owned)
}

pub fn guard() -> i32 {
    let command = text(&read_event(), "/tool_input/command").unwrap_or_default();
    match composition::evaluate_command().execute(&command) {
        Verdict::Allowed => 0,
        Verdict::Blocked(block) => {
            eprintln!("BLOCKED by governance (governance guard): {}", block.reason());
            eprintln!("If this is really necessary, ask the user to run it manually.");
            BLOCK_EXIT_CODE
        }
    }
}

pub fn audit() -> i32 {
    let event = read_event();
    let tool_event = ToolEvent {
        session: text(&event, "/session_id"),
        command: text(&event, "/tool_input/command"),
        description: text(&event, "/tool_input/description"),
        interrupted: event.pointer("/tool_response/interrupted").and_then(Value::as_bool).unwrap_or(false),
    };
    let user = env::var("USER").unwrap_or_default();
    if let Err(error) = composition::record_audit().execute(&user, tool_event) {
        eprintln!("audit: {error}");
    }
    0
}
