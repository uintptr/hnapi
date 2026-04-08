use crate::models::{CommentTree, Item, User};
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};

// ── Private helpers ──────────────────────────────────────────────────────────

/// Pure core of [`relative_time`]; accepts `now` explicitly for testability.
///
/// # Arguments
///
/// * `timestamp` - Unix timestamp to describe.
/// * `now`       - Current Unix timestamp to measure against.
fn relative_time_inner(timestamp: u64, now: u64) -> String {
    let diff = now.saturating_sub(timestamp);
    if diff < 60 {
        "just now".to_string()
    } else if diff < 3_600 {
        let m = diff / 60;
        format!("{} min{} ago", m, if m == 1 { "" } else { "s" })
    } else if diff < 86_400 {
        let h = diff / 3_600;
        format!("{} hr{} ago", h, if h == 1 { "" } else { "s" })
    } else if diff < 86_400 * 30 {
        let d = diff / 86_400;
        format!("{} day{} ago", d, if d == 1 { "" } else { "s" })
    } else if diff < 86_400 * 365 {
        let mo = diff / (86_400 * 30);
        format!("{} month{} ago", mo, if mo == 1 { "" } else { "s" })
    } else {
        let y = diff / (86_400 * 365);
        format!("{} year{} ago", y, if y == 1 { "" } else { "s" })
    }
}

/// Format a Unix timestamp as a human-readable relative time string.
fn relative_time(timestamp: u64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    relative_time_inner(timestamp, now)
}

/// Extract the registrable domain from a URL, stripping the `www.` prefix.
///
/// # Examples
///
/// ```text
/// "https://www.example.com/foo/bar"  ->  "example.com"
/// "https://blog.rust-lang.org/post"  ->  "blog.rust-lang.org"
/// ```
fn extract_domain(url: &str) -> &str {
    url.split("://")
        .nth(1)
        .unwrap_or(url)
        .split('/')
        .next()
        .unwrap_or(url)
        .trim_start_matches("www.")
}

/// Strip HTML tags from `html` and decode common HTML entities.
///
/// Block-level elements (`<p>`, `<br>`, `<pre>`) are converted to newlines so
/// that HN comment text renders sensibly in a plain-text terminal.
fn strip_html(html: &str) -> String {
    // Replace block elements with newlines before the tag-stripping pass.
    // Multiple `replace` calls each allocate a new `String`; this is
    // acceptable here because HN comment strings are short (< a few KB).
    let expanded = html
        .replace("<p>", "\n\n")
        .replace("</p>", "")
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n")
        .replace("<pre>", "\n```\n")
        .replace("</pre>", "\n```\n");

    // Single-pass tag stripping using a simple two-state machine.
    let mut result = String::with_capacity(expanded.len());
    let mut in_tag = false;
    for c in expanded.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => result.push(c),
            _ => {}
        }
    }

    // Decode the HTML entities that the HN API commonly produces.
    result
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#x2F;", "/")
        .replace("&#x2f;", "/")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&#38;", "&")
}

/// Print a single comment and all of its fetched children, indented by depth.
fn print_comment_tree(tree: &CommentTree, depth: usize) {
    let item = &tree.item;

    if item.deleted.unwrap_or(false) || item.dead.unwrap_or(false) {
        return;
    }

    // Two spaces of indentation per depth level; `>` prefix for nested replies.
    let indent = "  ".repeat(depth);
    let by = item.by.as_deref().unwrap_or("[deleted]");
    let time_str = item.time.map(relative_time).unwrap_or_default();

    print!("{}", indent);
    if depth > 0 {
        // Use plain `>` rather than a unicode arrow so the output stays ASCII.
        print!("{}", "> ".dimmed());
    }
    print!("{}", by.green().bold());
    println!("  {}", time_str.dimmed());

    if let Some(text) = &item.text {
        let stripped = strip_html(text);
        let text_indent = format!("{}  ", indent);
        for line in stripped.trim().lines() {
            println!("{}{}", text_indent, line);
        }
    }
    println!();

    for child in &tree.children {
        print_comment_tree(child, depth + 1);
    }

    // Indicate how many replies were not fetched due to the max-children limit.
    let total = item.kids.as_ref().map(Vec::len).unwrap_or(0);
    let shown = tree.children.len();
    if total > shown && shown > 0 {
        let reply_indent = "  ".repeat(depth + 1);
        println!(
            "{}{}",
            reply_indent,
            format!(
                "({} more repl{})",
                total - shown,
                if total - shown == 1 { "y" } else { "ies" }
            )
            .dimmed()
        );
        println!();
    }
}

// ── Public display functions ─────────────────────────────────────────────────

/// Print a numbered list of story items to stdout.
///
/// # Arguments
///
/// * `items` - Stories in rank order (rank 1 = index 0).
pub fn print_stories(items: &[Item]) {
    for (i, item) in items.iter().enumerate() {
        let rank = i + 1;
        let title = item.title.as_deref().unwrap_or("[no title]");
        let by = item.by.as_deref().unwrap_or("unknown");
        let time_str = item.time.map(relative_time).unwrap_or_default();
        let score = item.score.unwrap_or(0);
        let comments = item.descendants.unwrap_or(0);
        let is_job = item.item_type.as_deref() == Some("job");

        print!("{:>3}. ", rank.to_string().dimmed());
        print!("{}", title.bold());
        if let Some(url) = &item.url {
            print!(" {}", format!("({})", extract_domain(url)).dimmed());
        }
        println!();

        print!("      ");
        if !is_job {
            print!("{} ", format!("^ {}", score).yellow());
            print!("{} ", "|".dimmed());
        }
        print!("{} ", format!("by {}", by).cyan());
        print!("{} ", "|".dimmed());
        print!("{}", time_str.dimmed());
        if !is_job {
            print!(" {} ", "|".dimmed());
            print!("{}", format!("{} comments", comments).green());
        }
        println!();
        println!();
    }
}

/// Print a full item view: metadata, body text, and the pre-fetched comment thread.
///
/// # Arguments
///
/// * `item`     - The root story or post.
/// * `comments` - Top-level comment trees, already fetched and depth-limited.
pub fn print_item(item: &Item, comments: &[CommentTree]) {
    let sep = "-".repeat(60);

    println!("{}", sep.dimmed());
    println!(
        "{}",
        item.title.as_deref().unwrap_or("[no title]").bold().white()
    );
    if let Some(url) = &item.url {
        println!("{}", url.cyan());
    }
    println!("{}", sep.dimmed());

    let score = item.score.unwrap_or(0);
    let by = item.by.as_deref().unwrap_or("unknown");
    let time_str = item.time.map(relative_time).unwrap_or_default();
    let descendants = item.descendants.unwrap_or(0);

    print!("{}", format!("^ {} points", score).yellow().bold());
    print!("  {}", format!("by {}", by).cyan());
    print!("  {}", time_str.dimmed());
    if item.item_type.as_deref() != Some("job") {
        print!("  {}", format!("{} comments", descendants).green());
    }
    println!();
    println!("{}", sep.dimmed());

    if let Some(text) = &item.text {
        let stripped = strip_html(text);
        let trimmed = stripped.trim();
        if !trimmed.is_empty() {
            println!();
            println!("{}", trimmed);
            println!();
        }
    }

    if comments.is_empty() {
        return;
    }

    let total_top_level = item.kids.as_ref().map(Vec::len).unwrap_or(0);
    println!();
    println!(
        "{}",
        format!("COMMENTS  (showing {} of {})", comments.len(), descendants).bold()
    );
    println!("{}", sep.dimmed());
    println!();

    for comment in comments {
        print_comment_tree(comment, 0);
    }

    let hidden = total_top_level.saturating_sub(comments.len());
    if hidden > 0 {
        println!(
            "{}",
            format!(
                "  ... and {} more top-level comment{}",
                hidden,
                if hidden == 1 { "" } else { "s" }
            )
            .dimmed()
        );
    }
}

/// Print a user profile to stdout.
///
/// # Arguments
///
/// * `user` - The user to display.
pub fn print_user(user: &User) {
    let sep = "-".repeat(60);

    println!("{}", sep.dimmed());
    println!("{}", user.id.bold().white());
    println!("{}", sep.dimmed());
    println!(
        "{} {}",
        "karma:".dimmed(),
        user.karma.to_string().yellow().bold()
    );
    println!(
        "{} {}",
        "joined:".dimmed(),
        relative_time(user.created).dimmed()
    );

    if let Some(about) = &user.about {
        let stripped = strip_html(about);
        let trimmed = stripped.trim();
        if !trimmed.is_empty() {
            println!();
            println!("{}", "about:".dimmed());
            println!("{}", trimmed);
        }
    }

    if let Some(submitted) = &user.submitted {
        println!();
        println!(
            "{} {}",
            "submissions:".dimmed(),
            submitted.len().to_string().cyan()
        );
    }

    println!("{}", sep.dimmed());
}

// ── JSON output ──────────────────────────────────────────────────────────────

/// JSON representation of a single story or job listing.
///
/// HTML is never present; `domain` is pre-computed from `url`.
#[derive(Serialize)]
struct StoryJson {
    id: u64,
    #[serde(rename = "type")]
    item_type: String,
    title: String,
    url: Option<String>,
    /// Registrable domain extracted from `url`, e.g. `"example.com"`.
    domain: Option<String>,
    by: String,
    score: i64,
    /// Total number of comments in the thread.
    comments: i64,
    time: u64,
}

/// JSON representation of a comment.
///
/// Body text is HTML-stripped. Nested replies follow the same schema.
#[derive(Serialize)]
struct CommentJson {
    id: u64,
    by: String,
    time: u64,
    /// Plain-text comment body (HTML stripped).
    text: String,
    replies: Vec<CommentJson>,
}

/// JSON representation of a full item view including its comment thread.
#[derive(Serialize)]
struct ItemJson {
    id: u64,
    #[serde(rename = "type")]
    item_type: String,
    title: Option<String>,
    url: Option<String>,
    by: String,
    score: i64,
    time: u64,
    /// Plain-text body (HTML stripped); present for Ask HN posts, polls, etc.
    text: Option<String>,
    /// Total comment count reported by the API.
    total_comments: i64,
    /// Fetched comment thread (depth- and count-limited).
    thread: Vec<CommentJson>,
}

/// JSON representation of a user profile.
#[derive(Serialize)]
struct UserJson {
    id: String,
    karma: i64,
    created: u64,
    /// Plain-text bio (HTML stripped).
    about: Option<String>,
    /// Total number of items ever submitted.
    submissions: usize,
}

/// Convert a [`CommentTree`] into a serialisable [`CommentJson`], stripping HTML.
fn comment_tree_to_json(tree: &CommentTree) -> CommentJson {
    CommentJson {
        id: tree.item.id,
        by: tree.item.by.clone().unwrap_or_default(),
        time: tree.item.time.unwrap_or_default(),
        text: tree
            .item
            .text
            .as_deref()
            .map(strip_html)
            .unwrap_or_default(),
        replies: tree.children.iter().map(comment_tree_to_json).collect(),
    }
}

/// Serialise a list of stories to pretty-printed JSON and write to stdout.
///
/// # Errors
///
/// Returns an error if serialisation fails.
pub fn print_stories_json(items: &[Item]) -> Result<()> {
    let views: Vec<StoryJson> = items
        .iter()
        .map(|item| StoryJson {
            id: item.id,
            item_type: item.item_type.clone().unwrap_or_default(),
            title: item.title.clone().unwrap_or_default(),
            domain: item.url.as_deref().map(|u| extract_domain(u).to_owned()),
            url: item.url.clone(),
            by: item.by.clone().unwrap_or_default(),
            score: item.score.unwrap_or(0),
            comments: item.descendants.unwrap_or(0),
            time: item.time.unwrap_or(0),
        })
        .collect();
    println!("{}", serde_json::to_string_pretty(&views)?);
    Ok(())
}

/// Serialise a full item with its comment thread to pretty-printed JSON and write to stdout.
///
/// # Arguments
///
/// * `item`     - The root story or post.
/// * `comments` - Pre-fetched, depth-limited top-level comment trees.
///
/// # Errors
///
/// Returns an error if serialisation fails.
pub fn print_item_json(item: &Item, comments: &[CommentTree]) -> Result<()> {
    let view = ItemJson {
        id: item.id,
        item_type: item.item_type.clone().unwrap_or_default(),
        title: item.title.clone(),
        url: item.url.clone(),
        by: item.by.clone().unwrap_or_default(),
        score: item.score.unwrap_or(0),
        time: item.time.unwrap_or(0),
        text: item.text.as_deref().map(strip_html),
        total_comments: item.descendants.unwrap_or(0),
        thread: comments.iter().map(comment_tree_to_json).collect(),
    };
    println!("{}", serde_json::to_string_pretty(&view)?);
    Ok(())
}

/// Serialise a user profile to pretty-printed JSON and write to stdout.
///
/// # Errors
///
/// Returns an error if serialisation fails.
pub fn print_user_json(user: &User) -> Result<()> {
    let view = UserJson {
        id: user.id.clone(),
        karma: user.karma,
        created: user.created,
        about: user.about.as_deref().map(strip_html),
        submissions: user.submitted.as_ref().map(Vec::len).unwrap_or(0),
    };
    println!("{}", serde_json::to_string_pretty(&view)?);
    Ok(())
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_time_inner_just_now() {
        assert_eq!(relative_time_inner(1_000, 1_020), "just now");
    }

    #[test]
    fn relative_time_inner_singular_minute() {
        assert_eq!(relative_time_inner(1_000, 1_090), "1 min ago");
    }

    #[test]
    fn relative_time_inner_plural_minutes() {
        assert_eq!(relative_time_inner(1_000, 1_300), "5 mins ago");
    }

    #[test]
    fn relative_time_inner_singular_hour() {
        assert_eq!(relative_time_inner(0, 3_600), "1 hr ago");
    }

    #[test]
    fn relative_time_inner_plural_hours() {
        assert_eq!(relative_time_inner(0, 7_200), "2 hrs ago");
    }

    #[test]
    fn relative_time_inner_singular_day() {
        assert_eq!(relative_time_inner(0, 86_400), "1 day ago");
    }

    #[test]
    fn relative_time_inner_plural_days() {
        assert_eq!(relative_time_inner(0, 86_400 * 3), "3 days ago");
    }

    #[test]
    fn relative_time_inner_singular_year() {
        assert_eq!(relative_time_inner(0, 86_400 * 400), "1 year ago");
    }

    #[test]
    fn relative_time_inner_plural_years() {
        assert_eq!(relative_time_inner(0, 86_400 * 800), "2 years ago");
    }

    #[test]
    fn extract_domain_strips_scheme_and_www() {
        assert_eq!(
            extract_domain("https://www.example.com/foo/bar"),
            "example.com"
        );
        assert_eq!(
            extract_domain("http://news.ycombinator.com"),
            "news.ycombinator.com"
        );
        assert_eq!(
            extract_domain("https://blog.rust-lang.org/post"),
            "blog.rust-lang.org"
        );
    }

    #[test]
    fn extract_domain_no_scheme() {
        // Falls back to the full string when there is no "://" separator.
        assert_eq!(extract_domain("example.com/path"), "example.com");
    }

    #[test]
    fn strip_html_removes_inline_tags() {
        assert_eq!(strip_html("hello <b>world</b>").trim(), "hello world");
    }

    #[test]
    fn strip_html_converts_p_to_newlines() {
        let out = strip_html("<p>first</p><p>second</p>");
        assert!(out.contains("first"));
        assert!(out.contains("second"));
        // <p> tags become double-newlines.
        assert!(out.contains("\n\n"));
    }

    #[test]
    fn strip_html_decodes_common_entities() {
        assert_eq!(strip_html("&amp; &lt; &gt; &quot;"), "& < > \"");
    }

    #[test]
    fn strip_html_decodes_slash_entity() {
        assert_eq!(strip_html("a&#x2F;b"), "a/b");
    }

    #[test]
    fn strip_html_empty_input() {
        assert_eq!(strip_html(""), "");
    }
}
