use serde_json::value::Index;
use serde_json::{Map, Value};

static NULL: Value = Value::Null;

pub trait Lookup {
    fn at<I: Index>(&self, index: I) -> &Value;

    fn put(&mut self, key: &str, value: Value) -> anyhow::Result<()>;
}

impl Lookup for Value {
    #[inline]
    fn at<I: Index>(&self, index: I) -> &Value {
        self.get(index).unwrap_or(&NULL)
    }

    fn put(&mut self, key: &str, value: Value) -> anyhow::Result<()> {
        if self.is_null() {
            *self = Value::Object(Map::new());
        }
        let Value::Object(map) = self else {
            anyhow::bail!("cannot set {key} on {self}");
        };
        map.insert(key.to_owned(), value);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::Lookup;

    #[test]
    fn at_reads_like_indexing() {
        let value = json!({"a": [1, {"b": "c"}], "n": null});
        assert_eq!(value.at("a").at(1).at("b"), &value["a"][1]["b"]);
        assert_eq!(value.at("missing"), &value["missing"]);
        assert_eq!(value.at("a").at(9), &value["a"][9]);
        assert_eq!(value.at(0), &value[0]);
        assert_eq!(value.at("a").at("b"), &value["a"]["b"]);
        assert!(value.at("n").at("deeper").is_null());
    }

    #[test]
    fn put_writes_like_indexing() {
        let mut indexed = json!({"a": 1});
        let mut put = indexed.clone();
        indexed["a"] = json!(2);
        indexed["b"] = json!("new");
        put.put("a", json!(2)).unwrap();
        put.put("b", json!("new")).unwrap();
        assert_eq!(put, indexed);
        let mut null = serde_json::Value::Null;
        null.put("x", json!(true)).unwrap();
        assert_eq!(null, json!({"x": true}));
        assert!(json!([1]).put("x", json!(1)).is_err());
    }
}
