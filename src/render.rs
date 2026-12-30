use crate::quota::{Decision, Quota};
use chrono::Utc;

pub fn show(title: &str, result: Result<Quota, &str>, tty: bool, color: bool) {
    println!("  {}", paint(title, "1;96", color));
    let quota = match result {
        Ok(quota) => quota,
        Err(message) => {
            println!("    {}", paint(message, "90", color));
            if tty {
                println!();
            }
            return;
        }
    };
    for window in &quota.windows {
        let meter = match window.remaining_percent {
            Some(percent) if tty => {
                let filled = (percent * 0.2).round() as usize;
                let bar = format!("{}{}", "━".repeat(filled), "┄".repeat(20 - filled));
                let shade = if percent <= 10.0 {
                    "91"
                } else if percent <= 30.0 {
                    "93"
                } else {
                    "92"
                };
                format!("{}  {percent:>5.1}% left", paint(&bar, shade, color))
            }
            Some(percent) => format!("{percent:.1}% left"),
            None => window.remaining_count.map_or_else(
                || "remaining unknown".into(),
                |count| format!("{count} left"),
            ),
        };
        let reset = window.resets_at.map_or_else(String::new, |time| {
            format!(
                "  ·  reset {}",
                countdown(time.saturating_sub(Utc::now().timestamp()))
            )
        });
        println!(
            "    {:<28} {meter}{reset}",
            format!("{} / {}", window.group, window.window)
        );
    }
    match quota.decision(10.0) {
        Decision::Stop => println!("    {}", paint("■  Limit reached", "91", color)),
        Decision::Pause => println!("    {}", paint("◆  Running low", "93", color)),
        Decision::Unknown => println!("    Quota incomplete"),
        Decision::Continue => {}
    }
    if let Some(time) = quota.observed_at {
        println!(
            "    Snapshot age: {}",
            countdown(Utc::now().timestamp().saturating_sub(time))
        );
    }
    if tty {
        println!();
    }
}

fn paint(value: &str, code: &str, color: bool) -> String {
    if color {
        format!("\x1b[{code}m{value}\x1b[0m")
    } else {
        value.into()
    }
}

fn countdown(seconds: i64) -> String {
    match seconds {
        ..=0 => "now".into(),
        1..=59 => format!("{seconds}s"),
        60..=3599 => format!("{}m", seconds / 60),
        3600..=86399 => format!("{}h {:02}m", seconds / 3600, seconds / 60 % 60),
        _ => format!("{}d {}h", seconds / 86400, seconds / 3600 % 24),
    }
}
