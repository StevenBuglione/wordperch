use serde_json::{Value, json};
use wordperch_signals::metric::{BOUNDS, Sample};
use wordperch_signals::record::{Field, Level, Record, Severity};
use wordperch_telemetry_api::Batch;

use crate::records::value;

const PART: usize = 500;
const BODY: usize = 900 * 1024;

fn split(items: &[Value], wrap: &impl Fn(&[Value]) -> Value) -> Vec<Vec<u8>> {
    items.chunks(PART).flat_map(|part| fitted(part, wrap)).collect()
}

fn fitted(items: &[Value], wrap: &impl Fn(&[Value]) -> Value) -> Vec<Vec<u8>> {
    let body = wrap(items).to_string().into_bytes();
    if body.len() <= BODY {
        return vec![body];
    }
    if items.len() < 2 {
        return Vec::new();
    }
    let (first, second) = items.split_at(items.len() / 2);
    let mut bodies = fitted(first, wrap);
    bodies.extend(fitted(second, wrap));
    bodies
}

fn nanos(at: i64) -> String {
    i128::from(at).saturating_mul(1_000_000).to_string()
}

fn text(value: &str) -> Value {
    json!({ "stringValue": value })
}

fn attribute(name: &str, field: &Field) -> Value {
    let value = match value(field) {
        Value::Number(number) => json!({ "intValue": number.to_string() }),
        Value::Bool(flag) => json!({ "boolValue": flag }),
        other @ (Value::Null | Value::String(_) | Value::Array(_) | Value::Object(_)) => {
            text(other.as_str().unwrap_or_default())
        }
    };
    json!({ "key": name, "value": value })
}

fn attributes(record: &Record) -> Vec<Value> {
    record
        .fields()
        .iter()
        .map(|(name, field)| attribute(name.as_str(), field))
        .collect()
}

fn resource(version: &str, device: bool) -> Value {
    json!({ "attributes": [
        { "key": "service.name", "value": text(if device { "wordperch-app" } else { "wordperch-server" }) },
        { "key": "service.version", "value": text(version) },
    ] })
}

fn scope() -> Value {
    json!({ "name": "wordperch" })
}

fn span(record: &Record) -> Option<Value> {
    let (Some(trace), Some(span), parent) = record.trace() else {
        return None;
    };
    let took = i64::try_from(record.took()?.as_millis()).unwrap_or(i64::MAX);
    let kind = if record.kind().as_str() == "request" { 2 } else { 1 };
    let status = if record.shown_severity() == Severity::Error {
        2
    } else {
        0
    };
    Some(json!({
        "traceId": trace.to_string(),
        "spanId": span.to_string(),
        "parentSpanId": parent.map_or_default(|id| id.to_string()),
        "name": record.kind().as_str(),
        "kind": kind,
        "startTimeUnixNano": nanos(record.at()),
        "endTimeUnixNano": nanos(record.at().saturating_add(took)),
        "attributes": attributes(record),
        "status": { "code": status },
    }))
}

fn log(record: &Record) -> Value {
    let (trace, span, parent) = record.trace();
    let number = match record.shown_severity() {
        Severity::Info => 9,
        Severity::Warn => 13,
        Severity::Error => 17,
    };
    json!({
        "timeUnixNano": nanos(record.at()),
        "severityNumber": number,
        "severityText": record.shown_severity().as_str(),
        "eventName": record.kind().as_str(),
        "body": text(record.kind().as_str()),
        "attributes": attributes(record),
        "traceId": trace.map_or_default(|id| id.to_string()),
        "spanId": span.or(parent).map_or_default(|id| id.to_string()),
    })
}

fn point(now: i64, sample: &Sample) -> Value {
    let values = &sample.values;
    let seconds = values.sum.as_secs_f64();
    let bounds: Vec<f64> = BOUNDS
        .iter()
        .map(|bound| std::time::Duration::from_millis(*bound).as_secs_f64())
        .collect();
    let cells: Vec<String> = values.cells.iter().map(u64::to_string).collect();
    json!({
        "startTimeUnixNano": nanos(now.saturating_sub(1)),
        "timeUnixNano": nanos(now),
        "count": values.count.to_string(),
        "sum": seconds,
        "max": values.longest.as_secs_f64(),
        "bucketCounts": cells,
        "explicitBounds": bounds,
        "attributes": [
            { "key": "wordperch.of", "value": text(sample.what.as_str()) },
            { "key": "wordperch.result", "value": text(sample.result.as_str()) },
        ],
    })
}

fn bodies(version: &str, spans: bool, device: bool, items: &[Value]) -> Vec<Vec<u8>> {
    let (whole, scoped, each) = if spans {
        ("resourceSpans", "scopeSpans", "spans")
    } else {
        ("resourceLogs", "scopeLogs", "logRecords")
    };
    split(
        items,
        &|part| json!({ whole: [{ "resource": resource(version, device), scoped: [{ "scope": scope(), each: part }] }] }),
    )
}

fn metrics(version: &str, now: i64, samples: &[Sample], gauges: &[(&'static str, i64)]) -> Vec<Vec<u8>> {
    let mut told: Vec<Value> = samples
        .iter()
        .map(|sample| {
            json!({
                "name": sample.metric.as_str(),
                "unit": "s",
                "histogram": { "aggregationTemporality": 1, "dataPoints": [point(now, sample)] },
            })
        })
        .collect();
    told.extend(gauges.iter().map(|(name, latest)| {
        json!({
            "name": name,
            "gauge": { "dataPoints": [{ "timeUnixNano": nanos(now), "asInt": latest.to_string() }] },
        })
    }));
    split(&told, &|part| {
        json!({ "resourceMetrics": [{
            "resource": resource(version, false),
            "scopeMetrics": [{ "scope": scope(), "metrics": part }],
        }] })
    })
}

pub(crate) fn batch(
    version: &str,
    now: i64,
    records: &[Record],
    samples: &[Sample],
    gauges: &[(&'static str, i64)],
) -> Batch {
    let mut batch = Batch::default();
    for device in [false, true] {
        let everyday = || {
            records
                .iter()
                .filter(move |record| *record.level() == Level::Everyday && record.reporter().is_some() == device)
        };
        let spans: Vec<Value> = everyday().filter_map(span).collect();
        let logs: Vec<Value> = everyday().filter(|record| span(record).is_none()).map(log).collect();
        batch.traces.extend(bodies(version, true, device, &spans));
        batch.logs.extend(bodies(version, false, device, &logs));
    }
    batch.metrics = metrics(version, now, samples, gauges);
    batch
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_batch_is_split_to_fit_a_message() {
        let long = "x".repeat(20_000);
        let items: Vec<Value> = (0..200).map(|n| json!({ "n": n, "text": long })).collect();
        let bodies = split(&items, &|part| json!({ "all": part }));
        assert!(bodies.len() > 4 && bodies.iter().all(|body| body.len() <= BODY));
        let told: Vec<i64> = bodies
            .iter()
            .flat_map(|body| {
                let read: Value = serde_json::from_slice(body).unwrap();
                read["all"].as_array().unwrap().clone()
            })
            .map(|item| item["n"].as_i64().unwrap())
            .collect();
        assert_eq!(told, (0..200).collect::<Vec<_>>());
    }
}
