mod api;
mod display;
mod error;
mod models;

use anyhow::Result;
use api::HnClient;
use clap::{Parser, Subcommand};
use display::{
    print_item, print_item_json, print_stories, print_stories_json, print_user, print_user_json,
};
use futures::future::join_all;
use indicatif::{ProgressBar, ProgressStyle};
use std::time::Duration;

/// Command-line interface definition.
#[derive(Parser)]
#[command(
    name = "hncli",
    about = "Hacker News in your terminal",
    version,
    long_about = None
)]
struct Cli {
    /// Output raw JSON instead of formatted terminal display.
    ///
    /// Suitable for piping into other tools or LLM context. HTML is stripped
    /// from all text fields; `domain` is pre-computed from `url`.
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Commands,
}

/// All available subcommands.
#[derive(Subcommand)]
enum Commands {
    /// Show top stories
    Top {
        /// Number of stories to show
        #[arg(short, long, default_value = "30")]
        limit: usize,
    },
    /// Show new stories
    New {
        /// Number of stories to show
        #[arg(short, long, default_value = "30")]
        limit: usize,
    },
    /// Show best stories
    Best {
        /// Number of stories to show
        #[arg(short, long, default_value = "30")]
        limit: usize,
    },
    /// Show Ask HN posts
    Ask {
        /// Number of posts to show
        #[arg(short, long, default_value = "30")]
        limit: usize,
    },
    /// Show Show HN posts
    Show {
        /// Number of posts to show
        #[arg(short, long, default_value = "30")]
        limit: usize,
    },
    /// Show job postings
    Jobs {
        /// Number of postings to show
        #[arg(short, long, default_value = "30")]
        limit: usize,
    },
    /// View a story or comment thread by item ID
    Item {
        /// Item ID
        id: u64,
        /// Levels of comment nesting to fetch
        #[arg(short, long, default_value = "3")]
        depth: usize,
        /// Maximum comments to fetch per nesting level
        #[arg(short, long, default_value = "10")]
        max: usize,
    },
    /// View a user profile
    User {
        /// HN username (case-sensitive)
        username: String,
    },
}

// ── Private helpers ──────────────────────────────────────────────────────────

/// Create a spinner-style progress bar with a contextual message.
///
/// The spinner ticks every 80 ms and writes to stderr, so it does not
/// pollute stdout when output is piped.
///
/// # Arguments
///
/// * `msg` - Message displayed next to the spinner; should describe the
///   operation in progress (e.g. `"Fetching 30 top stories..."`).
fn spinner(msg: impl Into<String>) -> ProgressBar {
    let pb = ProgressBar::new_spinner();
    pb.set_style(
        ProgressStyle::with_template("{spinner:.cyan} {msg}").expect("valid progress bar template"),
    );
    pb.enable_steady_tick(Duration::from_millis(80));
    pb.set_message(msg.into());
    pb
}

/// Run `fut`, optionally wrapping it in a spinner while it is pending.
///
/// When `show` is `false` (e.g. in `--json` mode) the future runs without any
/// terminal output, keeping stdout clean for downstream consumers.
///
/// # Arguments
///
/// * `msg`  - Spinner message used when `show` is `true`.
/// * `show` - Whether to display the spinner.
/// * `fut`  - Future to await.
async fn with_spinner<F, T>(msg: impl Into<String>, show: bool, fut: F) -> T
where
    F: std::future::Future<Output = T>,
{
    if show {
        let pb = spinner(msg);
        let result = fut.await;
        pb.finish_and_clear();
        result
    } else {
        fut.await
    }
}

// ── Entry point ───────────────────────────────────────────────────────────────

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let client = HnClient::new()?;
    // Spinners are suppressed in --json mode to keep stdout clean.
    let progress = !cli.json;

    match cli.command {
        Commands::Top { limit } => {
            let ids: Vec<u64> = client
                .top_stories()
                .await?
                .into_iter()
                .take(limit)
                .collect();
            let stories = with_spinner(
                format!("Fetching {} top stories...", ids.len()),
                progress,
                client.get_items(&ids),
            )
            .await;
            if cli.json {
                print_stories_json(&stories)?;
            } else {
                print_stories(&stories);
            }
        }
        Commands::New { limit } => {
            let ids: Vec<u64> = client
                .new_stories()
                .await?
                .into_iter()
                .take(limit)
                .collect();
            let stories = with_spinner(
                format!("Fetching {} new stories...", ids.len()),
                progress,
                client.get_items(&ids),
            )
            .await;
            if cli.json {
                print_stories_json(&stories)?;
            } else {
                print_stories(&stories);
            }
        }
        Commands::Best { limit } => {
            let ids: Vec<u64> = client
                .best_stories()
                .await?
                .into_iter()
                .take(limit)
                .collect();
            let stories = with_spinner(
                format!("Fetching {} best stories...", ids.len()),
                progress,
                client.get_items(&ids),
            )
            .await;
            if cli.json {
                print_stories_json(&stories)?;
            } else {
                print_stories(&stories);
            }
        }
        Commands::Ask { limit } => {
            let ids: Vec<u64> = client
                .ask_stories()
                .await?
                .into_iter()
                .take(limit)
                .collect();
            let stories = with_spinner(
                format!("Fetching {} Ask HN posts...", ids.len()),
                progress,
                client.get_items(&ids),
            )
            .await;
            if cli.json {
                print_stories_json(&stories)?;
            } else {
                print_stories(&stories);
            }
        }
        Commands::Show { limit } => {
            let ids: Vec<u64> = client
                .show_stories()
                .await?
                .into_iter()
                .take(limit)
                .collect();
            let stories = with_spinner(
                format!("Fetching {} Show HN posts...", ids.len()),
                progress,
                client.get_items(&ids),
            )
            .await;
            if cli.json {
                print_stories_json(&stories)?;
            } else {
                print_stories(&stories);
            }
        }
        Commands::Jobs { limit } => {
            let ids: Vec<u64> = client
                .job_stories()
                .await?
                .into_iter()
                .take(limit)
                .collect();
            let stories = with_spinner(
                format!("Fetching {} job postings...", ids.len()),
                progress,
                client.get_items(&ids),
            )
            .await;
            if cli.json {
                print_stories_json(&stories)?;
            } else {
                print_stories(&stories);
            }
        }
        Commands::Item { id, depth, max } => {
            let item = with_spinner(
                format!("Loading item {}...", id),
                progress,
                client.get_item(id),
            )
            .await?;

            match item {
                None => {
                    if cli.json {
                        println!("null");
                    } else {
                        eprintln!("Item {} not found.", id);
                    }
                }
                Some(item) => {
                    let kid_ids: Vec<u64> = item
                        .kids
                        .as_deref()
                        .unwrap_or(&[])
                        .iter()
                        .copied()
                        .take(max)
                        .collect();

                    let comment_trees: Vec<_> = with_spinner(
                        format!(
                            "Loading comments (depth {}, up to {} per level)...",
                            depth, max
                        ),
                        progress,
                        join_all(
                            kid_ids
                                .iter()
                                .map(|&kid| client.fetch_comment_tree(kid, depth, max)),
                        ),
                    )
                    .await
                    .into_iter()
                    .flatten()
                    .collect();

                    if cli.json {
                        print_item_json(&item, &comment_trees)?;
                    } else {
                        print_item(&item, &comment_trees);
                    }
                }
            }
        }
        Commands::User { username } => {
            let user = with_spinner(
                format!("Loading user {}...", username),
                progress,
                client.get_user(&username),
            )
            .await?;

            match user {
                None => {
                    if cli.json {
                        println!("null");
                    } else {
                        eprintln!("User '{}' not found.", username);
                    }
                }
                Some(user) => {
                    if cli.json {
                        print_user_json(&user)?;
                    } else {
                        print_user(&user);
                    }
                }
            }
        }
    }

    Ok(())
}
