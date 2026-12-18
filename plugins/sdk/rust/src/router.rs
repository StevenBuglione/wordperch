//! Endpoints: a [`Router`] declares them once, for [`Plugin::start`](crate::Plugin::start) and for dispatching
//! [`Plugin::handle`](crate::Plugin::handle), and helpers read requests and write responses.

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{Access, BookQuery, Caller, Endpoint, Method, Request, Response, ViewAction, ViewRequest};

/// What answers one endpoint: the plugin and the request.
pub type Handler<P> = fn(&P, &Request) -> Result<Response, String>;

/// A plugin's endpoints and their handlers. The server matches the URL, checks the caller's access and fills in the
/// path parameters; the router only picks the handler for the declared method and path.
pub struct Router<P> {
    routes: Vec<(Endpoint, Handler<P>)>,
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

    /// Adds an endpoint. `path` is lowercase segments with `{name}` placeholders, such as `hello/{name}`, served at
    /// `/api/v2/plugins/<plugin id>/api/<path>`.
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

    pub fn get(self, path: &str, access: Access, handler: Handler<P>) -> Self {
        self.route(Method::Get, path, access, handler)
    }

    pub fn post(self, path: &str, access: Access, handler: Handler<P>) -> Self {
        self.route(Method::Post, path, access, handler)
    }

    pub fn put(self, path: &str, access: Access, handler: Handler<P>) -> Self {
        self.route(Method::Put, path, access, handler)
    }

    pub fn delete(self, path: &str, access: Access, handler: Handler<P>) -> Self {
        self.route(Method::Delete, path, access, handler)
    }

    /// The endpoints, for [`Contributions::routes`](crate::Contributions::routes).
    pub fn endpoints(&self) -> Vec<Endpoint> {
        self.routes.iter().map(|(endpoint, _)| endpoint.clone()).collect()
    }

    /// Runs the handler for the request's declared method and path. A request for an endpoint the router doesn't
    /// declare is an error, which the server sends as 502 `plugin_failed`.
    pub fn handle(&self, plugin: &P, request: Request) -> Result<Response, String> {
        let found = self
            .routes
            .iter()
            .find(|(e, _)| e.method == request.method && e.path == request.path);
        match found {
            Some((_, handler)) => handler(plugin, &request),
            None => Err(format!(
                "no handler for {} {}",
                method_name(request.method),
                request.path
            )),
        }
    }
}

/// The path parameters of `path` if it matches the endpoint path `pattern`, as the server matches them: each
/// `{name}` takes one non-empty segment.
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
            Some(_) => return None,
            None if want == got => {}
            None => return None,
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
    /// The server's owner.
    pub fn owner() -> Self {
        Self {
            role: Access::Owner,
            reader_id: None,
        }
    }

    /// A reader, by id.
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
    /// A request as the server makes it, for tests: the declared `path` that matched, with no parameters.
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

    pub fn with_param(mut self, name: &str, value: &str) -> Self {
        self.path_parameters.push((name.into(), value.into()));
        self
    }

    pub fn with_query(mut self, name: &str, value: &str) -> Self {
        match self.query.iter_mut().find(|(key, _)| key == name) {
            Some((_, values)) => values.push(value.into()),
            None => self.query.push((name.into(), vec![value.into()])),
        }
        self
    }

    pub fn with_body(mut self, json: impl Into<String>) -> Self {
        self.body = Some(json.into());
        self
    }

    /// A path parameter, such as `name` for `hello/{name}`.
    pub fn param(&self, name: &str) -> Option<&str> {
        self.path_parameters
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// The first value of a query parameter.
    pub fn query_value(&self, name: &str) -> Option<&str> {
        self.query_values(name).first().map(String::as_str)
    }

    /// Every value of a query parameter, in order.
    pub fn query_values(&self, name: &str) -> &[String] {
        self.query
            .iter()
            .find(|(key, _)| key == name)
            .map_or(&[], |(_, values)| values.as_slice())
    }

    /// The JSON body read as `T`.
    pub fn json<T: DeserializeOwned>(&self) -> Result<T, String> {
        let body = self.body.as_deref().ok_or("the request has no body")?;
        serde_json::from_str(body).map_err(|error| format!("the body isn't what this endpoint takes: {error}"))
    }
}

impl Response {
    /// `status` with `value` as its JSON body.
    pub fn json<T: Serialize + ?Sized>(status: u16, value: &T) -> Self {
        Self {
            status,
            body: Some(serde_json::to_string(value).expect("a JSON value")),
        }
    }

    /// 200 with `value` as its JSON body.
    pub fn ok<T: Serialize + ?Sized>(value: &T) -> Self {
        Self::json(200, value)
    }

    /// `status` with no body.
    pub fn empty(status: u16) -> Self {
        Self { status, body: None }
    }
}

impl ViewRequest {
    /// A request for a view with no book, as for the home and settings slots.
    pub fn new(caller: Caller) -> Self {
        Self {
            caller,
            book: None,
            book_id: None,
            href: None,
        }
    }

    /// The book a `book-detail` or `reader` view is shown for.
    pub fn with_book(mut self, id: &str, book: Option<BookQuery>) -> Self {
        self.book_id = Some(id.into());
        self.book = book;
        self
    }

    /// The chapter open in the reader, for `reader` views.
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

    /// A switch's new state.
    pub fn with_on(mut self, on: bool) -> Self {
        self.on = Some(on);
        self
    }

    /// A choice's picked value.
    pub fn with_value(mut self, value: &str) -> Self {
        self.value = Some(value.into());
        self
    }
}
