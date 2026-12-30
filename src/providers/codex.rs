use crate::{
    process::probe,
    quota::{Quota, Window, safe_label},
};
use serde_json::{Value, json};
use std::io::BufRead;

pub fn fetch() -> Result<Quota, &'static str> {
    let request = [
        json!({"method":"initialize","id":1,"params":{"clientInfo":{"name":"qwota","version":env!("CARGO_PKG_VERSION")}}}),
        json!({"method":"initialized"}),
        json!({"method":"account/rateLimits/read","id":2}),
    ]
    .map(|message| format!("{message}\n"))
    .concat();

    probe("codex", &["app-server"], request.as_bytes(), |reader| {
        for line in reader.lines() {
            let line = line.map_err(|_| "could not read Codex App Server")?;
            let Ok(message) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if message["id"] == 2 {
                let result = message
                    .get("result")
                    .ok_or("Codex did not return quota; check `codex login status`")?;
                return parse(result);
            }
        }
        Err("Codex App Server closed before returning quota")
    })
}

fn parse(result: &Value) -> Result<Quota, &'static str> {
    let mut quota = Quota {
        blocked: result["ordinaryUsageAllowed"] == false,
        ..Quota::default()
    };
    let mut buckets = result["rateLimitsByLimitId"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    if let Some(base) = result["rateLimits"].as_object() {
        let id = base
            .get("limitId")
            .and_then(Value::as_str)
            .unwrap_or("codex");
        buckets
            .entry(id)
            .or_insert_with(|| Value::Object(base.clone()));
    }

    for (id, bucket) in buckets {
        let group = safe_label(bucket["limitName"].as_str().unwrap_or(&id));
        for key in ["primary", "secondary"] {
            let window = &bucket[key];
            if window.is_null() {
                continue;
            }
            let label = match window["windowDurationMins"].as_i64() {
                Some(minutes) if minutes % 1440 == 0 => format!("{}d", minutes / 1440),
                Some(minutes) if minutes % 60 == 0 => format!("{}h", minutes / 60),
                Some(minutes) => format!("{minutes}m"),
                None => key.to_owned(),
            };
            quota.windows.push(Window {
                group: group.clone(),
                window: label,
                remaining_percent: window["usedPercent"].as_f64().and_then(Window::remaining),
                resets_at: window["resetsAt"].as_i64(),
                ..Window::default()
            });
        }
    }
    if quota.windows.is_empty() && !quota.blocked {
        Err("Codex account did not expose quota windows")
    } else {
        Ok(quota)
    }
}
