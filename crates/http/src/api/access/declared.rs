use std::collections::BTreeMap;
use std::sync::LazyLock;

use axum::http::Method;
use wordperch_contract::contract::{Display, Needs};
use wordperch_contract::operations;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Declared {
    pub(super) needs: Needs,
    pub(super) from_a_tv_too: bool,
}

#[derive(Default)]
struct Branch {
    named: BTreeMap<&'static str, Branch>,
    any: Option<Box<Branch>>,
    declared: Option<Declared>,
}

impl Branch {
    fn add(&mut self, path: &'static str, declared: Declared) {
        let mut at = self;
        for segment in path.split('/') {
            at = if open(segment) {
                at.any.get_or_insert_default()
            } else {
                at.named.entry(segment).or_default()
            };
        }
        at.declared.get_or_insert(declared);
    }

    fn find(&self, path: &str) -> Option<Declared> {
        let (segment, rest) = match path.split_once('/') {
            Some((segment, rest)) => (segment, Some(rest)),
            None => (path, None),
        };
        let onward = |branch: &Self| match rest {
            Some(rest) => branch.find(rest),
            None => branch.declared,
        };
        self.named
            .get(segment)
            .and_then(onward)
            .or_else(|| self.any.as_deref().filter(|_| !segment.is_empty()).and_then(onward))
    }
}

static OPERATIONS: LazyLock<Vec<(Method, Branch)>> = LazyLock::new(|| {
    let mut found: Vec<(Method, Branch)> = Vec::new();
    let mut add = |method: &str, path: &'static str, declared: Declared| {
        let Ok(method) = method.to_uppercase().parse::<Method>() else {
            return;
        };
        if let Some((_, branch)) = found.iter_mut().find(|(known, _)| *known == method) {
            branch.add(path, declared);
        } else {
            let mut branch = Branch::default();
            branch.add(path, declared);
            found.push((method, branch));
        }
    };
    for item in operations::paths() {
        for operation in item.operations {
            let declared = Declared {
                needs: operation.needs,
                from_a_tv_too: operation.display == Display::Same,
            };
            add(operation.method.key(), item.path, declared);
        }
    }
    for socket in operations::websockets() {
        let declared = Declared {
            needs: socket.needs,
            from_a_tv_too: false,
        };
        add("get", socket.path, declared);
    }
    found
});

fn open(segment: &str) -> bool {
    segment.starts_with('{')
}

fn plugin_endpoint(path: &str) -> Option<&str> {
    let (plugin, rest) = path.strip_prefix("/api/v2/plugins/")?.split_once("/api")?;
    let whole = rest.is_empty() || rest.starts_with('/');
    (whole && !plugin.is_empty() && !plugin.contains('/')).then_some("/api/v2/plugins/{id}/api/{path}")
}

fn enrichment_field(path: &str) -> Option<&str> {
    let (edition, _) = path.strip_prefix("/api/v2/editions/")?.split_once("/enrichments/")?;
    (!edition.is_empty() && !edition.contains('/')).then_some("/api/v2/editions/{edition}/enrichments/{field}")
}

fn open_ended(path: &str) -> &str {
    plugin_endpoint(path).or_else(|| enrichment_field(path)).unwrap_or(path)
}

pub(super) fn declared(method: &Method, path: &str) -> Option<Declared> {
    let path = open_ended(path);
    let method = if *method == Method::HEAD { &Method::GET } else { method };
    OPERATIONS
        .iter()
        .find(|(known, _)| known == method)
        .and_then(|(_, branch)| branch.find(path))
}
