use std::sync::Mutex;

use serde_json::{Value, json};

use super::inspect::{decode, image_id, inspect, libpod_inspect, security, tar, version};
use super::wire::{Attach, Reply, empty, reply};
use super::{Kind, Request, State, Transcript, lock};

pub(super) fn route(kind: Kind, request: &Request, state: &Mutex<State>) -> Reply {
    let path = request.target.split('?').next().unwrap_or("").to_owned();
    let segments: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let mut state = lock(state);
    match (request.method.as_str(), segments.as_slice()) {
        ("GET", ["_ping"]) => empty(200),
        ("GET", ["version"]) => reply(200, version(kind)),
        ("GET", ["info"]) => reply(200, json!({"SecurityOptions": security(kind)})),
        ("GET", ["v4.0.0", "libpod", "info"]) if kind == Kind::Podman => {
            reply(200, json!({"host": {"security": {"rootless": true}}}))
        }
        ("GET", ["images", "json"]) => reply(
            200,
            Value::Array(
                state
                    .images
                    .iter()
                    .map(|(reference, labels)| json!({"Id": image_id(reference), "Labels": labels}))
                    .collect(),
            ),
        ),
        ("GET", ["images", name @ .., "json"]) => match known(&state, &name.join("/")) {
            Some(reference) => reply(
                200,
                json!({"Id": image_id(&reference), "Config": {"Labels": state.images.get(&reference)}}),
            ),
            None => reply(404, json!({"message": "no such image"})),
        },
        ("DELETE", ["images", name @ ..]) => match known(&state, &name.join("/")) {
            Some(reference) => {
                state.images.remove(&reference);
                reply(200, json!([{"Deleted": image_id(&reference)}]))
            }
            None => reply(404, json!({"message": "no such image"})),
        },
        ("POST", ["build"]) => build(&mut state, request),
        ("POST", ["volumes", "create"]) => {
            let name = field(request, "Name");
            let labels = request
                .json()
                .and_then(|b| b.get("Labels").cloned())
                .filter(Value::is_object)
                .unwrap_or(json!({}));
            let volume = json!({"Name": name, "Driver": "local", "Mountpoint": format!("/volumes/{name}/_data"),
                "Labels": labels, "Scope": "local", "Options": {}});
            state.volumes.insert(name, volume.clone());
            reply(201, volume)
        }
        ("GET", ["volumes", name]) => found(state.volumes.get(*name).cloned()),
        ("DELETE", ["volumes", name]) => empty(if state.volumes.remove(*name).is_some() {
            204
        } else {
            404
        }),
        ("POST", ["networks", "create"]) => {
            let internal = request
                .json()
                .and_then(|b| b.get("Internal").and_then(Value::as_bool))
                .unwrap_or(false);
            state.networks.insert(field(request, "Name"), internal);
            reply(201, json!({"Id": "net"}))
        }
        ("GET", ["networks", name]) => found(state.networks.get(*name).map(|i| json!({"Internal": i}))),
        ("POST", ["networks", name, "connect"]) => connect(&mut state, name, request),
        _ => containers(kind, request, &segments, &mut state),
    }
}

fn containers(kind: Kind, request: &Request, segments: &[&str], state: &mut State) -> Reply {
    match (request.method.as_str(), segments) {
        ("POST", ["containers", "create"]) => create(state, request),
        ("GET", ["containers", "json"]) => reply(
            200,
            Value::Array(
                state
                    .containers
                    .iter()
                    .map(|(id, spec)| json!({"Id": id, "Labels": spec["Labels"]}))
                    .collect(),
            ),
        ),
        ("GET", ["containers", id, "json"]) => match state.containers.get(*id) {
            Some(spec) => reply(200, inspect(kind, spec, state.connected.get(*id))),
            None => reply(404, json!({"message": "no such container"})),
        },
        ("GET", ["v4.0.0", "libpod", "containers", id, "json"]) if kind == Kind::Podman => {
            found(state.containers.get(*id).map(libpod_inspect))
        }
        ("POST", ["containers", id, "attach"]) => match state.containers.get(*id) {
            Some(spec) => attach(state, id, spec),
            None => reply(404, json!({"message": "no such container"})),
        },
        ("POST", ["containers", id, "wait"])
            if state.killed.iter().any(|k| k == id) && state.containers.contains_key(*id) =>
        {
            reply(200, json!({"StatusCode": 137}))
        }
        ("POST", ["containers", id, "wait"]) => match state.containers.get(*id) {
            Some(spec) => reply(200, json!({"StatusCode": transcript(state, id, spec).exit})),
            None => reply(404, json!({"message": "no such container"})),
        },
        ("POST", ["containers", id, "kill"]) if state.containers.contains_key(*id) => {
            state.killed.push((*id).to_owned());
            empty(204)
        }
        ("POST", ["containers", id, "stop"]) if state.containers.contains_key(*id) => {
            state.stopped.push((*id).to_owned());
            let spec = state.containers.get(*id).cloned().unwrap_or_default();
            if transcript(state, id, &spec).stops.is_none() {
                state.killed.push((*id).to_owned());
            }
            empty(204)
        }
        ("POST", ["containers", id, "start" | "kill" | "stop"]) => {
            empty(if state.containers.contains_key(*id) { 204 } else { 404 })
        }
        ("PUT", ["containers", id, "archive"]) if kind == Kind::Docker && state.containers.contains_key(*id) => {
            reply(400, json!({"message": "container rootfs is marked read-only"}))
        }
        ("PUT", ["containers", id, "archive"]) => empty(if state.containers.contains_key(*id) { 200 } else { 404 }),
        ("GET", ["containers", id, "archive"]) if state.containers.contains_key(*id) => archive(state, request),
        ("DELETE", ["containers", id]) => empty(if state.containers.remove(*id).is_some() {
            204
        } else {
            404
        }),
        _ => reply(
            500,
            json!({"message": format!("the fake engine has no {}", request.line())}),
        ),
    }
}

fn create(state: &mut State, request: &Request) -> Reply {
    state.next += 1;
    let id = format!("c{}", state.next);
    let spec = request.json().unwrap_or(Value::Null);
    let image = spec.get("Image").and_then(Value::as_str).unwrap_or_default().to_owned();
    let queued = state
        .queues
        .get_mut(&image)
        .and_then(std::collections::VecDeque::pop_front);
    let program = state.programs.0.get(&image).cloned();
    let assigned = queued
        .or_else(|| program.and_then(|p| p.start(&spec)))
        .unwrap_or_else(|| state.scripts.get(&image).cloned().unwrap_or_default());
    state.assigned.insert(id.clone(), assigned);
    state.containers.insert(id.clone(), spec);
    reply(201, json!({"Id": id, "Warnings": []}))
}

fn attach(state: &State, id: &str, spec: &Value) -> Reply {
    let script = transcript(state, id, spec);
    let command = spec["Cmd"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    Reply {
        status: 101,
        body: None,
        raw: None,
        hold: script.held.then(|| id.to_owned()),
        attach: Some(Attach {
            container: id.to_owned(),
            image: spec["Image"].as_str().unwrap_or_default().to_owned(),
            command,
            transcript: script,
        }),
    }
}

fn known(state: &State, name: &str) -> Option<String> {
    if state.images.contains_key(name) {
        return Some(name.to_owned());
    }
    state.images.keys().find(|r| image_id(r) == name).cloned()
}

fn build(state: &mut State, request: &Request) -> Reply {
    let query = request.target.split_once('?').map_or("", |(_, q)| q);
    let tag = query
        .split('&')
        .find_map(|p| p.strip_prefix("t="))
        .map(|t| t.replace("%2F", "/").replace("%3A", ":").replace("%40", "@"));
    let Some(tag) = tag else {
        return reply(400, json!({"message": "no tag"}));
    };
    let mut labels = serde_json::Map::new();
    let text = String::from_utf8_lossy(&request.body);
    for line in text.lines().filter_map(|l| l.strip_prefix("LABEL ")) {
        let mut stream = serde_json::Deserializer::from_str(line).into_iter::<Value>();
        let key = stream.next().and_then(Result::ok);
        let rest = line.get(stream.byte_offset()..).unwrap_or("").trim_start_matches('=');
        let value = serde_json::from_str::<Value>(rest).ok();
        if let (Some(Value::String(key)), Some(value)) = (key, value) {
            labels.insert(key, value);
        }
    }
    state.images.insert(tag.clone(), Value::Object(labels));
    let id = image_id(&tag);
    reply(200, json!({"stream": format!("Successfully built {}", &id[7..19])}))
}

fn transcript(state: &State, id: &str, spec: &Value) -> Transcript {
    state.assigned.get(id).cloned().unwrap_or_else(|| {
        spec["Image"]
            .as_str()
            .and_then(|image| state.scripts.get(image))
            .cloned()
            .unwrap_or_default()
    })
}

fn archive(state: &State, request: &Request) -> Reply {
    let query = request.target.split_once('?').map_or("", |(_, q)| q);
    let path = query
        .split('&')
        .find_map(|p| p.strip_prefix("path="))
        .map_or_else(String::new, decode);
    let Some(contents) = state.files.get(&path) else {
        return reply(404, json!({"message": "no such file"}));
    };
    let name = path.rsplit('/').next().unwrap_or(&path);
    empty(200).with_raw(tar(name, contents))
}

fn connect(state: &mut State, network: &str, request: &Request) -> Reply {
    let container = field(request, "Container");
    if !state.networks.contains_key(network) || !state.containers.contains_key(&container) {
        return reply(404, json!({"message": "no such network or container"}));
    }
    state.connected.entry(container).or_default().push(network.to_owned());
    empty(200)
}

fn field(request: &Request, name: &str) -> String {
    request
        .json()
        .and_then(|b| b.get(name).and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_default()
}

fn found(value: Option<Value>) -> Reply {
    match value {
        Some(value) => reply(200, value),
        None => reply(404, json!({"message": "not found"})),
    }
}
