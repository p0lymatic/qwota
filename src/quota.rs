use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Window {
    pub group: String,
    pub window: String,
    pub remaining_percent: Option<f64>,
    pub remaining_count: Option<f64>,
    pub resets_at: Option<i64>,
}

impl Window {
    pub fn remaining(used_percent: f64) -> Option<f64> {
        (0.0..=100.0)
            .contains(&used_percent)
            .then_some(100.0 - used_percent)
    }
}

#[derive(Default)]
pub struct Quota {
    pub windows: Vec<Window>,
    pub blocked: bool,
    pub observed_at: Option<i64>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Decision {
    Continue,
    Pause,
    Stop,
    Unknown,
}

impl Quota {
    pub fn decision(&self, reserve: f64) -> Decision {
        if self.blocked
            || self
                .windows
                .iter()
                .any(|w| w.remaining_percent == Some(0.0) || w.remaining_count == Some(0.0))
        {
            Decision::Stop
        } else if self
            .windows
            .iter()
            .any(|w| w.remaining_percent.is_some_and(|p| p <= reserve))
        {
            Decision::Pause
        } else if self.windows.is_empty()
            || self
                .windows
                .iter()
                .any(|w| w.remaining_percent.is_none() && w.remaining_count.is_none())
        {
            Decision::Unknown
        } else {
            Decision::Continue
        }
    }
}

pub fn safe_label(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .take(100)
        .collect()
}
