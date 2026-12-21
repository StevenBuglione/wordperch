use super::{MOST_READ, Refused, State, Value, library_upstream};
impl library_upstream::Host for State {
    async fn upstream(&mut self, op: String, input: String) -> wasmtime::Result<Result<String, String>> {
        if let Some(request) = &mut self.request {
            return Ok(request
                .execute(&op, &input, self.sink.as_ref())
                .await
                .map_err(|e| e.reason().to_owned()));
        }
        let Some(upstream) = &self.upstream else {
            return Ok(Err("contract".into()));
        };
        let Ok(input) = serde_json::from_str::<Value>(&input) else {
            return Ok(Err("contract".into()));
        };
        let mut answer = match upstream.ask(&op, &input) {
            Ok(answer) => answer,
            Err(Refused::Unavailable) => return Ok(Err("unavailable".into())),
            Err(Refused::Contract) => return Ok(Err("contract".into())),
        };
        if op == "file"
            && let Some(object) = answer.as_object_mut()
        {
            let book = input.get("book").and_then(Value::as_str).unwrap_or_default();
            match upstream.open(input.get("account").unwrap_or(&Value::Null), book) {
                Some(file) => {
                    let handle = i32::try_from(self.files.len()).unwrap_or(i32::MAX) + 1;
                    self.files.insert(handle, file);
                    object.insert("handle".into(), handle.into());
                }
                None => answer = Value::Null,
            }
        }
        Ok(Ok(answer.to_string()))
    }

    fn read(&mut self, handle: i32, max: u32) -> wasmtime::Result<Result<Vec<u8>, String>> {
        let Some(file) = self.files.get_mut(&handle) else {
            return Ok(Err("no such file".into()));
        };
        let mut bytes = vec![0; usize::try_from(max).map_or(MOST_READ, |max| max.min(MOST_READ))];
        Ok(match file.read(&mut bytes) {
            Ok(n) => {
                bytes.truncate(n);
                Ok(bytes)
            }
            Err(_) => Err("unavailable".into()),
        })
    }

    async fn sink(&mut self, bytes: Vec<u8>) -> wasmtime::Result<Result<(), String>> {
        if self.request.is_some() {
            return Ok(Err("denied".into()));
        }
        let Some(sink) = &self.sink else {
            return Ok(Err("no sink".into()));
        };
        Ok(sink.send(bytes).await.map_err(|_| "the sink is closed".to_owned()))
    }
}
