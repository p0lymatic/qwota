mod process;
mod providers;
mod quota;
mod render;

use clap::{Parser, Subcommand, ValueEnum};
use quota::{Decision, Quota};
use std::{io::IsTerminal, process::ExitCode};

#[derive(Clone, Copy, ValueEnum, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
enum Provider {
    Codex,
    #[value(alias = "agy")]
    Antigravity,
    #[value(alias = "claude-code")]
    Claude,
}

impl Provider {
    fn title(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Antigravity => "Antigravity",
            Self::Claude => "Claude Code",
        }
    }

    fn fetch(self) -> Result<Quota, &'static str> {
        match self {
            Self::Codex => providers::codex::fetch(),
            Self::Antigravity => providers::antigravity::fetch(),
            Self::Claude => providers::claude::fetch(),
        }
    }
}

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[arg(value_enum)]
    provider: Option<Provider>,
    #[command(subcommand)]
    command: Option<Mode>,
}

#[derive(Subcommand)]
enum Mode {
    /// Read Claude Code status-line JSON from stdin and save its quota
    ClaudeStatusline,
    /// Emit one compact JSON object and a decision exit code
    Agent {
        #[arg(value_enum)]
        provider: Provider,
        /// Pause at or below this percentage remaining
        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u8).range(0..=100))]
        reserve: u8,
        /// Filter windows by group name (case insensitive)
        #[arg(long)]
        group: Option<String>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Some(Mode::ClaudeStatusline) => match providers::claude::capture() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("qwota: {error}");
                ExitCode::FAILURE
            }
        },
        Some(Mode::Agent {
            provider,
            reserve,
            group,
        }) => {
            let result = provider.fetch().and_then(|mut quota| {
                if let Some(group) = group {
                    quota
                        .windows
                        .retain(|window| window.group.eq_ignore_ascii_case(&group));
                    if quota.windows.is_empty() && !quota.blocked {
                        return Err("no quota windows matched this group");
                    }
                }
                Ok(quota)
            });
            let empty = Quota::default();
            let quota = result.as_ref().unwrap_or(&empty);
            let decision = quota.decision(f64::from(reserve));
            println!(
                "{}",
                serde_json::json!({
                    "provider": provider,
                    "decision": decision,
                    "reserve_percent": reserve,
                    "observed_at": quota.observed_at,
                    "windows": quota.windows,
                    "error": result.err(),
                })
            );
            ExitCode::from(match decision {
                Decision::Continue => 0,
                Decision::Pause => 10,
                Decision::Stop => 11,
                Decision::Unknown => 12,
            })
        }
        None => {
            let providers = cli.provider.as_slice();
            let providers = if providers.is_empty() {
                Provider::value_variants()
            } else {
                providers
            };
            let tty = std::io::stdout().is_terminal();
            let color = tty
                && std::env::var_os("NO_COLOR").is_none()
                && std::env::var("TERM").as_deref() != Ok("dumb");

            if tty {
                println!("\n  ◈  qwota  ·  subscription headroom\n");
            }
            std::thread::scope(|scope| {
                let jobs: Vec<_> = providers
                    .iter()
                    .copied()
                    .map(|provider| (provider, scope.spawn(move || provider.fetch())))
                    .collect();
                for (provider, job) in jobs {
                    render::show(
                        provider.title(),
                        job.join().expect("quota reader"),
                        tty,
                        color,
                    );
                }
            });
            ExitCode::SUCCESS
        }
    }
}
