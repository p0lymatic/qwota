use crate::quota::{Quota, Window};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::{self, Read, Write},
    path::PathBuf,
};

const MAX_AGE_SECONDS: i64 = 15 * 60;

#[derive(Deserialize, Serialize)]
struct Snapshot {
    observed_at: i64,
    windows: Vec<Window>,
}

#[derive(Deserialize)]
struct StatusLine {
    rate_limits: Option<RateLimits>,
}

#[derive(Deserialize)]
struct RateLimits {
    five_hour: Option<Limit>,
    seven_day: Option<Limit>,
    spend_limit: Option<Limit>,
}

#[derive(Deserialize)]
struct Limit {
    used_percentage: Option<f64>,
    resets_at: Option<i64>,
}

fn cache_path() -> Option<PathBuf> {
    env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| env::home_dir().map(|path| path.join(".cache")))
        .map(|path| path.join("qwota/claude.json"))
}

pub fn fetch() -> Result<Quota, &'static str> {
    let path = cache_path().ok_or("Claude cache directory unavailable")?;
    let file = fs::File::open(path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            "no Claude snapshot; configure `qwota claude-statusline` in Claude Code"
        } else {
            "could not open Claude quota snapshot"
        }
    })?;
    let snapshot: Snapshot =
        serde_json::from_reader(file).map_err(|_| "invalid Claude quota snapshot")?;
    snapshot.quota_at(Utc::now().timestamp())
}

impl Snapshot {
    fn quota_at(mut self, now: i64) -> Result<Quota, &'static str> {
        if !(0..MAX_AGE_SECONDS).contains(&now.saturating_sub(self.observed_at)) {
            return Err("Claude snapshot expired; refresh it in Claude Code");
        }
        if self.windows.is_empty() {
            return Err("Claude Code status line did not report subscription quota");
        }
        for window in &mut self.windows {
            if window.resets_at.is_some_and(|reset| reset <= now) {
                window.remaining_percent = None;
            }
        }
        Ok(Quota {
            windows: self.windows,
            observed_at: Some(self.observed_at),
            ..Quota::default()
        })
    }
}

pub fn capture() -> Result<(), &'static str> {
    let mut buffer = Vec::new();
    io::stdin()
        .take(1024 * 1024 + 1)
        .read_to_end(&mut buffer)
        .map_err(|_| "could not read Claude status-line input")?;
    if buffer.len() > 1024 * 1024 {
        return Err("Claude status-line input is too large");
    }
    let status: StatusLine =
        serde_json::from_slice(&buffer).map_err(|_| "invalid Claude status-line input")?;
    let snapshot = Snapshot {
        observed_at: Utc::now().timestamp(),
        windows: windows(status),
    };

    let path = cache_path().ok_or("Claude cache directory unavailable")?;
    let dir = path.parent().expect("cache file has a parent");
    fs::create_dir_all(dir).map_err(|_| "could not create Claude cache directory")?;
    let mut file = tempfile::NamedTempFile::new_in(dir)
        .map_err(|_| "could not create temporary Claude snapshot")?;
    serde_json::to_writer(&mut file, &snapshot).map_err(|_| "could not write Claude snapshot")?;
    file.flush()
        .map_err(|_| "could not flush Claude snapshot")?;
    file.persist(path)
        .map_err(|_| "could not replace Claude snapshot")?;

    let parts: Vec<_> = snapshot
        .windows
        .iter()
        .filter_map(|window| {
            window
                .remaining_percent
                .map(|percent| format!("{} {:.1}% left", window.window, percent))
        })
        .collect();
    if !parts.is_empty() {
        println!("Claude · {}", parts.join("  ·  "));
    }
    Ok(())
}

fn windows(status: StatusLine) -> Vec<Window> {
    let Some(limits) = status.rate_limits else {
        return Vec::new();
    };
    [
        ("5h", limits.five_hour),
        ("7d", limits.seven_day),
        ("spend", limits.spend_limit),
    ]
    .into_iter()
    .filter_map(|(name, limit)| {
        let limit = limit?;
        Some(Window {
            group: "Claude".into(),
            window: name.into(),
            remaining_percent: limit.used_percentage.and_then(Window::remaining),
            resets_at: limit.resets_at.filter(|reset| *reset > 0),
            ..Window::default()
        })
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quota::Decision;

    #[test]
    fn expired_window_cannot_report_exhaustion_or_headroom() {
        let status = serde_json::from_str(
            r#"{"rate_limits":{"five_hour":{"used_percentage":100,"resets_at":200},"seven_day":{"used_percentage":20}}}"#,
        ).unwrap();
        let snapshot = Snapshot {
            observed_at: 100,
            windows: windows(status),
        };
        let fresh = Snapshot {
            observed_at: 100,
            windows: snapshot.windows.clone(),
        };
        assert!(fresh.quota_at(199).unwrap().decision(10.0) == Decision::Stop);
        assert!(snapshot.quota_at(200).unwrap().decision(10.0) == Decision::Unknown);
    }
}
