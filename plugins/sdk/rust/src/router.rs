use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{Access, BookQuery, Caller, Endpoint, Method, Request, Response, ViewAction, ViewRequest};

pub type Handler<P> = fn(&P, &Request) -> Result<Response, String>;

pub struct Router<P> {
    routes: Vec<(Endpoint, Handler<P>)>,
}

impl<P> std::fmt::Debug for Router<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.routes.iter().map(|(endpoint, _)| endpoint))
            .finish()
    }
}

impl<P> Default for Router<P> {
    fn default() -> Self {
        Self { routes: Vec::new() }
    }
}

impl<P> Router<P> {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn route(mut self, method: Method, path: &str, access: Access, handler: Handler<P>) -> Self {
        self.routes.push((
            Endpoint {
                method,
                path: path.into(),
                access,
            },
            handler,
        ));
        self
    }

    #[must_use]
    pub fn get(self, path: &str, access: Access, handler: Handler<P>) -> Self {
        self.route(Method::Get, path, access, handler)
    }

    #[must_use]
    pub fn post(self, path: &str, access: Access, handler: Handler<P>) -> Self {
        self.route(Method::Post, path, access, handler)
    }

    #[must_use]
    pub fn put(self, path: &str, access: Access, handler: Handler<P>) -> Self {
        self.route(Method::Put, path, access, handler)
    }

    #[must_use]
    pub fn delete(self, path: &str, access: Access, handler: Handler<P>) -> Self {
        self.route(Method::Delete, path, access, handler)
    }

    pub fn endpoints(&self) -> Vec<Endpoint> {
        self.routes.iter().map(|(endpoint, _)| endpoint.clone()).collect()
    }

    pub fn handle(&self, plugin: &P, request: Request) -> Result<Response, String> {
        let found = self
            .routes
            .iter()
            .find(|(e, _)| e.method == request.method && e.path == request.path);
        let Some((_, handler)) = found else {
            let Request { method, path, .. } = request;
            return Err(format!("no handler for {} {path}", method_name(method)));
        };
        handler(plugin, &request)
    }
}

pub fn match_path(pattern: &str, path: &str) -> Option<Vec<(String, String)>> {
    let wanted: Vec<&str> = pattern.split('/').collect();
    let given: Vec<&str> = path.split('/').collect();
    if wanted.len() != given.len() {
        return None;
    }
    let mut parameters = Vec::new();
    for (want, got) in wanted.iter().zip(&given) {
        match want.strip_prefix('{').and_then(|w| w.strip_suffix('}')) {
            Some(name) if !got.is_empty() => parameters.push((name.to_owned(), (*got).to_owned())),
            None if want == got => {}
            Some(_) | None => return None,
        }
    }
    Some(parameters)
}

pub(crate) fn method_name(method: Method) -> &'static str {
    match method {
        Method::Get => "GET",
        Method::Post => "POST",
        Method::Put => "PUT",
        Method::Delete => "DELETE",
    }
}

impl Caller {
    pub fn owner() -> Self {
        Self {
            role: Access::Owner,
            reader_id: None,
        }
    }

    pub fn reader(id: impl Into<String>) -> Self {
        Self {
            role: Access::Reader,
            reader_id: Some(id.into()),
        }
    }

    pub fn is_owner(&self) -> bool {
        self.role == Access::Owner
    }
}

impl Request {
    pub fn new(method: Method, path: &str, caller: Caller) -> Self {
        Self {
            method,
            path: path.into(),
            caller,
            path_parameters: Vec::new(),
            query: Vec::new(),
            body: None,
        }
    }

    #[must_use]
    pub fn with_param(mut self, name: &str, value: &str) -> Self {
        self.path_parameters.push((name.into(), value.into()));
        self
    }

    #[must_use]
    pub fn with_query(mut self, name: &str, value: &str) -> Self {
        match self.query.iter_mut().find(|(key, _)| key == name) {
            Some((_, values)) => values.push(value.into()),
            None => self.query.push((name.into(), vec![value.into()])),
        }
        self
    }

    #[must_use]
    pub fn with_body(mut self, json: impl Into<String>) -> Self {
        self.body = Some(json.into());
        self
    }

    pub fn param(&self, name: &str) -> Option<&str> {
        self.path_parameters
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    pub fn query_value(&self, name: &str) -> Option<&str> {
        self.query_values(name).first().map(String::as_str)
    }

    pub fn query_values(&self, name: &str) -> &[String] {
        self.query
            .iter()
            .find(|(key, _)| key == name)
            .map_or(&[], |(_, values)| values.as_slice())
    }

    pub fn json<T: DeserializeOwned>(&self) -> Result<T, String> {
        let body = self.body.as_deref().ok_or("the request has no body")?;
        serde_json::from_str(body).map_err(|error| format!("the body isn't what this endpoint takes: {error}"))
    }
}

impl Response {
    pub fn json<T: Serialize + ?Sized>(status: u16, value: &T) -> Self {
        match serde_json::to_string(value) {
            Ok(body) => Self {
                status,
                body: Some(body),
            },
            Err(_) => Self::empty(500),
        }
    }

    pub fn ok<T: Serialize + ?Sized>(value: &T) -> Self {
        Self::json(200, value)
    }

    pub fn empty(status: u16) -> Self {
        Self { status, body: None }
    }
}

impl ViewRequest {
    pub fn new(caller: Caller) -> Self {
        Self {
            caller,
            book: None,
            book_id: None,
            href: None,
        }
    }

    #[must_use]
    pub fn with_book(mut self, id: &str, book: Option<BookQuery>) -> Self {
        self.book_id = Some(id.into());
        self.book = book;
        self
    }

    #[must_use]
    pub fn with_href(mut self, href: &str) -> Self {
        self.href = Some(href.into());
        self
    }
}

impl ViewAction {
    pub fn new(action: &str, request: ViewRequest) -> Self {
        Self {
            action: action.into(),
            request,
            on: None,
            value: None,
        }
    }

    #[must_use]
    pub fn with_on(mut self, on: bool) -> Self {
        self.on = Some(on);
        self
    }

    #[must_use]
    pub fn with_value(mut self, value: &str) -> Self {
        self.value = Some(value.into());
        self
    }
}
