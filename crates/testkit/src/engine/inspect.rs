use serde_json::{Value, json};

use super::Kind;

pub(super) fn decode(text: &str) -> String {
    let mut rest = text.as_bytes();
    let mut out = Vec::with_capacity(rest.len());
    while let Some((&byte, tail)) = rest.split_first() {
        let hex = tail.get(..2).and_then(|h| std::str::from_utf8(h).ok());
        match (byte, hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(decoded)) => {
                out.push(decoded);
                rest = tail.get(2..).unwrap_or_default();
            }
            (byte, _) => {
                out.push(byte);
                rest = tail;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn put(header: &mut [u8; 512], at: usize, value: &[u8]) {
    if let Some(slot) = header.get_mut(at..at + value.len()) {
        slot.copy_from_slice(value);
    }
}

pub(super) fn tar(name: &str, contents: &[u8]) -> Vec<u8> {
    let mut header = [0u8; 512];
    put(&mut header, 0, name.as_bytes());
    put(&mut header, 100, b"0000644\0");
    put(&mut header, 108, b"0001750\0");
    put(&mut header, 116, b"0001750\0");
    put(&mut header, 124, format!("{:011o}\0", contents.len()).as_bytes());
    put(&mut header, 136, b"00000000000\0");
    put(&mut header, 148, b"        ");
    header[156] = b'0';
    put(&mut header, 257, b"ustar\x0000");
    let sum: u32 = header.iter().map(|b| u32::from(*b)).sum();
    put(&mut header, 148, format!("{sum:06o}\0 ").as_bytes());
    let mut out = header.to_vec();
    out.extend_from_slice(contents);
    out.resize(out.len().div_ceil(512) * 512 + 1024, 0);
    out
}

pub(super) fn version(kind: Kind) -> Value {
    match kind {
        Kind::Podman => json!({"Version": "5.4.0", "ApiVersion": "1.41", "Arch": "amd64", "Os": "linux",
            "Components": [{"Name": "Podman Engine", "Version": "5.4.0"}]}),
        Kind::Docker => json!({"Version": "28.0.0", "ApiVersion": "1.41", "Arch": "amd64", "Os": "linux",
            "Components": [{"Name": "Engine", "Version": "28.0.0"}]}),
    }
}

pub(super) fn security(kind: Kind) -> Value {
    match kind {
        Kind::Podman => json!(["name=seccomp,profile=default"]),
        Kind::Docker => json!(["name=seccomp,profile=builtin", "name=rootless"]),
    }
}

pub(super) fn image_id(reference: &str) -> String {
    use sha2::Digest;
    let digest = sha2::Sha256::digest(reference.as_bytes());
    digest.iter().fold(String::from("sha256:"), |mut out, b| {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
        out
    })
}

pub(super) fn libpod_inspect(spec: &Value) -> Value {
    let added: Vec<Value> = spec
        .pointer("/HostConfig/CapAdd")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|c| json!(format!("CAP_{c}")))
        .collect();
    let caps = if added.is_empty() {
        Value::Null
    } else {
        Value::Array(added)
    };
    json!({"EffectiveCaps": caps, "BoundingCaps": caps})
}

pub(super) fn inspect(kind: Kind, spec: &Value, connected: Option<&Vec<String>>) -> Value {
    let mut host = spec.get("HostConfig").cloned().unwrap_or(Value::Null);
    let network = host
        .get("NetworkMode")
        .and_then(Value::as_str)
        .unwrap_or("none")
        .to_owned();
    if kind == Kind::Podman {
        podman_host(&mut host, &network);
    }
    let mut attached: Vec<String> = if network == "none" { Vec::new() } else { vec![network] };
    attached.extend(connected.into_iter().flatten().cloned());
    attached.sort();
    attached.dedup();
    let networks: serde_json::Map<String, Value> = attached
        .iter()
        .enumerate()
        .map(|(index, name)| (name.clone(), json!({"IPAddress": format!("10.89.{index}.2")})))
        .collect();
    let mounts: Vec<Value> = spec
        .pointer("/HostConfig/Mounts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|m| json!({"Type": m["Type"], "Destination": m["Target"], "RW": m["ReadOnly"] != json!(true)}))
        .collect();
    json!({"HostConfig": host, "Config": {"User": spec["User"]}, "NetworkSettings": {"Networks": networks}, "Mounts": mounts})
}

fn podman_host(host: &mut Value, network: &str) {
    if host.is_null() {
        *host = Value::Object(serde_json::Map::new());
    }
    let Some(host) = host.as_object_mut() else { return };
    if network != "none" {
        host.insert("NetworkMode".to_owned(), json!("bridge"));
    }
    host.insert("CapDrop".to_owned(), json!(["CAP_CHOWN", "CAP_KILL", "CAP_SETUID"]));
    host.insert("CapAdd".to_owned(), json!([]));
}
