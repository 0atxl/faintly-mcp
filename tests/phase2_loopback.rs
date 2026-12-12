use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    process::{Command, Stdio},
    thread,
};

use serde_json::{Value, json};

const KEY: &str = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
fn envelope() -> Value {
    json!({
        "version": 1,
        "algorithm": "A256GCM",
        "iv": "AAECAwQFBgcICQoL",
        "ciphertext": "PCCgfreWq3TjY626ncsMBPe64hbKWbvEroBwCT9FIt5gfsmJzqZ3uk6GD4Hp7kZMiyEUr3b0wLVR4093bMHPzJhZqha881v2JMr0jgcULWciCYGVgohq"
    })
}

fn read_request(stream: &mut TcpStream) -> String {
    let mut request = Vec::new();
    let mut buffer = [0_u8; 4096];
    loop {
        let read = stream.read(&mut buffer).unwrap();
        request.extend_from_slice(&buffer[..read]);
        if request.windows(4).any(|window| window == b"\r\n\r\n") {
            break;
        }
    }
    let headers_end = request
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .unwrap()
        + 4;
    let headers = String::from_utf8_lossy(&request[..headers_end]);
    let length = headers
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then_some(value.trim())
        })
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    while request.len() < headers_end + length {
        let read = stream.read(&mut buffer).unwrap();
        request.extend_from_slice(&buffer[..read]);
    }
    String::from_utf8(request).unwrap()
}

fn respond(stream: &mut TcpStream, status: &str, response: &Value) {
    let body = serde_json::to_vec(response).unwrap();
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    stream.write_all(&body).unwrap();
}

fn fixture(status: &str, response: Value) -> (String, thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let status = status.to_owned();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let request = read_request(&mut stream);
        respond(&mut stream, &status, &response);
        request
    });
    (address, handle)
}

fn fixture_many(responses: Vec<(&str, Value)>) -> (String, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let responses = responses
        .into_iter()
        .map(|(status, body)| (status.to_owned(), body))
        .collect::<Vec<_>>();
    let handle = thread::spawn(move || {
        responses
            .into_iter()
            .map(|(status, response)| {
                let (mut stream, _) = listener.accept().unwrap();
                let request = read_request(&mut stream);
                respond(&mut stream, &status, &response);
                request
            })
            .collect()
    });
    (address, handle)
}

fn call(server: &str, name: &str, arguments: Value) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_faintly-mcp"))
        .env("FAINTLY_URL", server)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":name,"arguments":arguments}}),
    ] {
        writeln!(stdin, "{request}").unwrap();
    }
    let mut line = String::new();
    stdout.read_line(&mut line).unwrap();
    line.clear();
    stdout.read_line(&mut line).unwrap();
    let result = serde_json::from_str(&line).unwrap();
    drop(stdin);
    assert!(child.wait().unwrap().success());
    result
}

#[test]
fn create_encryption_keeps_plaintext_and_fragment_off_the_wire() {
    let (server, request) = fixture(
        "201 Created",
        json!({
            "slug": "radiantcolorfulpomeranian",
            "url": "https://faintly.cv/radiantcolorfulpomeranian",
            "expires_at": "2026-07-30T12:00:00Z"
        }),
    );
    let secret = "sensitive text that must not reach the server";
    let result = call(
        &server,
        "create_paste",
        json!({"content": secret, "encrypt": true}),
    );
    let captured = request.join().unwrap();

    assert!(result["result"].is_object(), "{result}");
    assert_eq!(result["result"]["structuredContent"]["encrypted"], true);
    assert_eq!(result["result"]["structuredContent"]["version"], 1);
    assert!(
        result["result"]["structuredContent"]["url"]
            .as_str()
            .unwrap()
            .contains('#')
    );
    assert!(!captured.contains(secret));
    assert!(!captured.contains(KEY));
    assert!(captured.contains("\"mode\": \"encrypted\""));
}

#[test]
fn get_decrypts_locally_and_never_sends_fragment() {
    let (server, request) = fixture(
        "200 OK",
        json!({
            "slug": "radiantcolorfulpomeranian",
            "envelope": envelope(),
            "is_encrypted": true,
            "crypto_version": 1,
            "burn_after_read": false,
            "expires_at": "2026-07-30T12:00:00Z",
            "created_at": "2026-07-29T12:00:00Z"
        }),
    );
    let target = format!("{server}/radiantcolorfulpomeranian#{KEY}");
    let result = call(&server, "get_paste", json!({"target": target}));
    let captured = request.join().unwrap();

    assert_eq!(result["result"]["structuredContent"]["state"], "active");
    assert_eq!(result["result"]["structuredContent"]["content"], "hello");
    assert!(!captured.contains(KEY));
    assert!(captured.starts_with("GET /api/v1/pastes/radiantcolorfulpomeranian"));
}

#[test]
fn get_returns_only_a_burn_confirmation() {
    let (server, request) = fixture(
        "200 OK",
        json!({"burn_after_read": true, "is_encrypted": true}),
    );
    let result = call(
        &server,
        "get_paste",
        json!({"target": "radiantcolorfulpomeranian"}),
    );
    let captured = request.join().unwrap();

    assert_eq!(
        result["result"]["structuredContent"]["state"],
        "burn_confirmation"
    );
    assert_eq!(result["result"]["structuredContent"]["encrypted"], true);
    assert!(result["result"]["structuredContent"]["content"].is_null());
    assert!(captured.starts_with("GET /api/v1/pastes/radiantcolorfulpomeranian"));
}

#[test]
fn consume_rejects_missing_confirmation_before_any_request() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let server = format!("http://{}", listener.local_addr().unwrap());
    listener.set_nonblocking(true).unwrap();
    let result = call(
        &server,
        "consume_paste",
        json!({"target": "radiantcolorfulpomeranian", "confirm_destroy": false}),
    );

    assert_eq!(result["result"]["isError"], true);
    assert_eq!(
        result["result"]["structuredContent"]["category"],
        "validation"
    );
    assert!(listener.accept().is_err());
}

#[test]
fn consume_fetches_burn_metadata_then_posts_exactly_once() {
    let paste = json!({
        "slug": "radiantcolorfulpomeranian",
        "payload": {"version": 1, "title": "", "language": "text", "content": "revealed"},
        "is_encrypted": false,
        "burn_after_read": true,
        "expires_at": "2026-07-30T12:00:00Z",
        "created_at": "2026-07-29T12:00:00Z"
    });
    let (server, requests) = fixture_many(vec![
        (
            "200 OK",
            json!({"burn_after_read": true, "is_encrypted": false}),
        ),
        ("200 OK", paste),
    ]);
    let result = call(
        &server,
        "consume_paste",
        json!({"target": "radiantcolorfulpomeranian", "confirm_destroy": true}),
    );
    let requests = requests.join().unwrap();

    assert_eq!(result["result"]["structuredContent"]["content"], "revealed");
    assert_eq!(requests.len(), 2);
    assert!(requests[0].starts_with("GET /api/v1/pastes/radiantcolorfulpomeranian"));
    assert!(requests[1].starts_with("POST /api/v1/pastes/radiantcolorfulpomeranian/consume"));
}

#[test]
fn encrypted_consume_reports_generic_decryption_failure_after_destruction() {
    let paste = json!({
        "slug": "radiantcolorfulpomeranian",
        "envelope": envelope(),
        "is_encrypted": true,
        "crypto_version": 1,
        "burn_after_read": true,
        "expires_at": "2026-07-30T12:00:00Z",
        "created_at": "2026-07-29T12:00:00Z"
    });
    let (server, requests) = fixture_many(vec![
        (
            "200 OK",
            json!({"burn_after_read": true, "is_encrypted": true}),
        ),
        ("200 OK", paste),
    ]);
    let wrong_key = "BwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyAhIiMkJSY";
    let target = format!("{server}/radiantcolorfulpomeranian#{wrong_key}");
    let result = call(
        &server,
        "consume_paste",
        json!({"target": target, "confirm_destroy": true}),
    );
    let requests = requests.join().unwrap();

    assert_eq!(result["result"]["isError"], true);
    assert_eq!(
        result["result"]["structuredContent"]["category"],
        "decryption"
    );
    assert_eq!(requests.len(), 2);
    assert!(!result.to_string().contains(wrong_key));
}
