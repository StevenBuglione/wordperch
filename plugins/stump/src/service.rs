use crate::{CONTRACT, Failure, MISSING, wordperch::plugin::library_upstream};
use serde_json::{Value, json};

pub(crate) trait Fields {
    fn text(&self, key: &str) -> Option<String>;
    fn required(&self, key: &str) -> Result<String, Failure>;
    fn number(&self, key: &str) -> Option<i32>;
    fn list(&self, key: &str) -> Result<&[Value], Failure>;
    fn strings(&self, key: &str) -> Vec<String>;
}
impl Fields for Value {
    fn text(&self, key: &str) -> Option<String> {
        self.get(key)?
            .as_str()
            .filter(|v| !v.trim().is_empty())
            .map(str::to_owned)
    }
    fn required(&self, key: &str) -> Result<String, Failure> {
        self.text(key).ok_or_else(|| CONTRACT.into())
    }
    fn number(&self, key: &str) -> Option<i32> {
        i32::try_from(self.get(key)?.as_i64()?).ok()
    }
    fn list(&self, key: &str) -> Result<&[Value], Failure> {
        self.get(key)
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .ok_or_else(|| CONTRACT.into())
    }
    fn strings(&self, key: &str) -> Vec<String> {
        self.list(key)
            .unwrap_or_default()
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    }
}

pub(crate) fn request(op: &str, path: &str, book: Option<&str>, body: Option<&Value>) -> Result<Value, Failure> {
    let input = json!({"path":path,"book":book,"body":body,"bearer":true});
    let reply = library_upstream::upstream(op, &input.to_string())?;
    serde_json::from_str(&reply).map_err(|_| CONTRACT.into())
}

pub(crate) fn query(document: &str, variables: &Value, key: &str) -> Result<Value, Failure> {
    let body = json!({"query":document,"variables":variables});
    let mut reply = request("lookup", "api/graphql", None, Some(&body))?;
    if reply
        .get("errors")
        .and_then(Value::as_array)
        .is_some_and(|e| !e.is_empty())
    {
        return Err("upstream_access_denied".into());
    }
    let row = reply.get_mut("data").and_then(|d| d.get_mut(key)).ok_or(CONTRACT)?;
    if row.is_null() {
        return Err(MISSING.into());
    }
    Ok(row.take())
}

pub(crate) fn id(value: &str) -> Result<&str, Failure> {
    if value.is_empty()
        || value.len() > 128
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(MISSING.into());
    }
    Ok(value)
}

pub(crate) fn page_count(reply: &Value, page: i32) -> Result<(bool, i32), Failure> {
    let info = reply.get("pageInfo").ok_or(CONTRACT)?;
    let pages = info.number("totalPages").ok_or(CONTRACT)?;
    let count = info.number("totalItems").ok_or(CONTRACT)?;
    if page < 1 || pages < 0 || count < 0 {
        return Err(CONTRACT.into());
    }
    Ok((page < pages, count))
}
