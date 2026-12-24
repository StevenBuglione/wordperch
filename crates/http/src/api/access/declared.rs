use std::collections::HashMap;
use std::sync::LazyLock;

use axum::http::Method;
use wordperch_contract::contract::{Display, Needs};
use wordperch_contract::operations;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Declared {
    pub(super) needs: Needs,
    pub(super) from_a_tv_too: bool,
}

struct Pattern {
    segments: Vec<&'static str>,
    declared: Declared,
}

type BySegments = HashMap<usize, Vec<Pattern>>;

static OPERATIONS: LazyLock<HashMap<Method, BySegments>> = LazyLock::new(|| {
    let mut found: HashMap<Method, BySegments> = HashMap::new();
    let mut add = |method: &str, path: &'static str, declared: Declared| {
        let segments: Vec<&'static str> = path.split('/').collect();
        let Ok(method) = method.to_uppercase().parse::<Method>() else {
            return;
        };
        found
            .entry(method)
            .or_default()
            .entry(segments.len())
            .or_default()
            .push(Pattern { segments, declared });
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
    for patterns in found.values_mut().flat_map(HashMap::values_mut) {
        patterns.sort_by_key(|pattern| pattern.segments.iter().map(|segment| open(segment)).collect::<Vec<_>>());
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
        .get(method)?
        .get(&path.split('/').count())?
        .iter()
        .find(|pattern| {
            pattern
                .segments
                .iter()
                .zip(path.split('/'))
                .all(|(want, got)| if open(want) { !got.is_empty() } else { *want == got })
        })
        .map(|pattern| pattern.declared)
}
