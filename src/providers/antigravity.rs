use crate::{
    process::probe,
    quota::{Quota, Window, safe_label},
};
use chrono::DateTime;
use serde::Deserialize;

#[derive(Deserialize)]
struct Report {
    status: String,
    command: Option<UsageCommand>,
}

#[derive(Deserialize)]
struct UsageCommand {
    data: UsageData,
}

#[derive(Deserialize)]
struct UsageData {
    groups: Vec<Group>,
}

#[derive(Deserialize)]
struct Group {
    name: String,
    buckets: Vec<Bucket>,
}

#[derive(Deserialize)]
struct Bucket {
    id: String,
    window: Option<String>,
    remaining_fraction: Option<f64>,
    remaining_amount: Option<f64>,
    reset_time: Option<String>,
}

pub fn fetch() -> Result<Quota, &'static str> {
    probe("agy", &["usage", "--json"], b"", |reader| {
        let report = serde_json::from_reader(reader)
            .map_err(|_| "agy did not return quota; check sign-in and run `agy usage`")?;
        parse(report)
    })
}

fn parse(report: Report) -> Result<Quota, &'static str> {
    if report.status != "SUCCESS" {
        return Err("agy could not read quota; run `agy usage` for details");
    }
    let groups = report
        .command
        .ok_or("agy returned no usage data")?
        .data
        .groups;
    let mut quota = Quota::default();
    for group in groups {
        for bucket in group.buckets {
            quota.windows.push(Window {
                group: safe_label(&group.name),
                window: safe_label(bucket.window.as_deref().unwrap_or(&bucket.id)),
                remaining_percent: bucket
                    .remaining_fraction
                    .filter(|value| (0.0..=1.0).contains(value))
                    .map(|value| value * 100.0),
                remaining_count: bucket.remaining_amount.filter(|value| *value >= 0.0),
                resets_at: bucket
                    .reset_time
                    .as_deref()
                    .and_then(|value| DateTime::parse_from_rfc3339(value).ok())
                    .map(|time| time.timestamp())
                    .filter(|time| *time > 0),
            });
        }
    }
    if quota.windows.is_empty() {
        Err("Antigravity account did not expose quota windows")
    } else {
        Ok(quota)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quota::Decision;

    #[test]
    fn keeps_separate_groups_and_distinguishes_empty_from_missing() {
        let raw = r#"{"status":"SUCCESS","command":{"data":{"groups":[
            {"name":"Gemini Models","buckets":[{"id":"gemini-5h","window":"5h","remaining_fraction":0.0,"reset_time":"2026-12-30T12:00:00Z"}]},
            {"name":"Claude and GPT models","buckets":[{"id":"3p-weekly"}]}
        ]}}}"#;
        let mut quota = parse(serde_json::from_str(raw).unwrap()).unwrap();
        assert_eq!(quota.windows[0].remaining_percent, Some(0.0));
        assert_eq!(quota.windows[0].resets_at, Some(1798632000));
        assert_eq!(quota.windows[1].remaining_percent, None);
        assert!(quota.decision(10.0) == Decision::Stop);
        quota.windows.remove(0);
        assert!(quota.decision(10.0) == Decision::Unknown);
    }
}
