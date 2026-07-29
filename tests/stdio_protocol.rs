use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
};

use serde_json::{Value, json};

fn receive(reader: &mut BufReader<impl std::io::Read>) -> Value {
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    serde_json::from_str(&line).unwrap()
}

#[test]
fn initializes_lists_versioned_schemas_and_redacts_stub_errors() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_0xbin-mcp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": {"name": "protocol-fixture", "version": "0.1.0"}
            }
        })
    )
    .unwrap();
    let initialized = receive(&mut stdout);
    assert_eq!(initialized["id"], 1);
    assert_eq!(initialized["result"]["serverInfo"]["name"], "0xbin");
    assert!(initialized["result"]["capabilities"]["tools"].is_object());

    writeln!(
        stdin,
        "{}",
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
    )
    .unwrap();
    writeln!(
        stdin,
        "{}",
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}})
    )
    .unwrap();
    let tools = receive(&mut stdout);
    assert_eq!(tools["id"], 2);
    let listed = tools["result"]["tools"].as_array().unwrap();
    assert_eq!(listed.len(), 3);
    let mut names = listed
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect::<Vec<_>>();
    names.sort_unstable();
    assert_eq!(names, ["consume_paste", "create_paste", "get_paste"]);
    for tool in listed {
        assert_eq!(tool["inputSchema"]["type"], "object");
        assert_eq!(
            tool["outputSchema"]["properties"]["version"]["type"],
            "integer"
        );
    }

    let secret = "this-paste-content-must-not-be-logged";
    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {"name": "create_paste", "arguments": {"content": secret}}
        })
    )
    .unwrap();
    let unavailable = receive(&mut stdout);
    assert_eq!(unavailable["id"], 3);
    assert_eq!(unavailable["result"]["isError"], true);
    assert_eq!(
        unavailable["result"]["structuredContent"]["category"],
        "internal"
    );
    assert!(!unavailable.to_string().contains(secret));

    drop(stdin);
    assert!(child.wait().unwrap().success());
}
