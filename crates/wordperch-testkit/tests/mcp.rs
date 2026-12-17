//! The MCP helper works against a server shaped like WordPerch's (`Mcp.kt`): JSON answers, no sessions, no stream,
//! 202 for notifications, 405 for GET and DELETE, and a bearer token on every request.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use wordperch_testkit::mcp::Agent;

const VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
const TOKEN: &str = "wp_agent_synthetic";

fn answer(request: &Value) -> Value {
    let id = request["id"].clone();
    let result = match request["method"].as_str() {
        Some("initialize") => {
            let asked = request["params"]["protocolVersion"]
                .as_str()
                .filter(|v| VERSIONS.contains(v));
            json!({"protocolVersion": asked.unwrap_or(VERSIONS[0]), "capabilities": {"tools": {}},
                "serverInfo": {"name": "WordPerch", "version": "0"}, "instructions": "Synthetic."})
        }
        Some("tools/list") => json!({"tools": [{"name": "search_library", "description": "Finds books.",
            "inputSchema": {"type": "object", "properties": {"query": {"type": "string"}}}}]}),
        Some("tools/call") => {
            let query = request["params"]["arguments"]["query"].as_str().unwrap_or("");
            json!({"content": [{"type": "text", "text": format!("found: {query}")}], "isError": false})
        }
        _ => return json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Method not found"}}),
    };
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn serve(stream: TcpStream, seen: &Mutex<Vec<String>>) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut writer = stream;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let (mut length, mut token) = (0, String::new());
        loop {
            let mut header = String::new();
            reader.read_line(&mut header)?;
            if header.trim().is_empty() {
                break;
            }
            let (name, value) = header.split_once(':').unwrap_or(("", ""));
            match name.to_ascii_lowercase().as_str() {
                "content-length" => length = value.trim().parse().unwrap_or(0),
                "authorization" => value.trim().clone_into(&mut token),
                _ => {}
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        let request: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        seen.lock()
            .map_err(|_| std::io::Error::other("poisoned"))?
            .push(format!(
                "{} {} {}",
                line.split(' ').next().unwrap_or(""),
                request["method"],
                token
            ));
        let (status, reply) = if !line.starts_with("POST ") {
            ("405 X\r\nAllow: POST", String::new())
        } else if request.get("id").is_none() {
            ("202 X", String::new())
        } else {
            ("200 X", answer(&request).to_string())
        };
        let head = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
            reply.len()
        );
        writer.write_all(head.as_bytes())?;
        writer.write_all(reply.as_bytes())?;
    }
}

#[tokio::test]
async fn an_agent_lists_and_calls_tools_with_its_token() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/mcp", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let shared = Arc::clone(&seen);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let seen = Arc::clone(&shared);
            std::thread::spawn(move || serve(stream, &seen));
        }
    });
    let agent = Agent::connect(&url, TOKEN).await.unwrap();
    assert_eq!(agent.server()["serverInfo"]["name"], "WordPerch");
    let tools = agent.tools().await.unwrap();
    assert_eq!(tools[0]["name"], "search_library");
    let found = agent.call("search_library", json!({"query": "river"})).await.unwrap();
    assert_eq!(found["content"][0]["text"], "found: river");
    assert!(agent.call("search_library", json!("river")).await.is_err());
    agent.close().await;
    let seen = seen.lock().unwrap().clone();
    let bearer = format!("Bearer {TOKEN}");
    assert!(seen.iter().all(|line| line.ends_with(&bearer)), "{seen:#?}");
    for method in [
        "\"initialize\"",
        "\"notifications/initialized\"",
        "\"tools/list\"",
        "\"tools/call\"",
    ] {
        assert!(seen.iter().any(|line| line.contains(method)), "{method} in {seen:#?}");
    }
}
