# hncli

A Hacker News command-line client written in Rust.

## Installation

```bash
cargo install --path .
```

Or build and run directly:

```bash
cargo run -- <COMMAND> [OPTIONS]
```

## Commands

| Command | Description |
|---------|-------------|
| `top` | Top-ranked stories |
| `new` | Most recently submitted stories |
| `best` | Highest-scored stories |
| `ask` | Ask HN posts |
| `show` | Show HN posts |
| `jobs` | Job postings |
| `item <ID>` | Story or comment thread by item ID |
| `user <USERNAME>` | User profile |

## Global Options

| Flag | Description |
|------|-------------|
| `--json` | Output raw JSON instead of formatted terminal display |
| `-h, --help` | Print help |
| `-V, --version` | Print version |

`--json` works with every command. Output has HTML stripped from all text fields and a pre-computed `domain` field extracted from `url`. Spinners are suppressed so stdout is clean JSON suitable for piping.

## Story List Commands

`top`, `new`, `best`, `ask`, `show`, and `jobs` all share the same options:

| Flag | Default | Description |
|------|---------|-------------|
| `-l, --limit <N>` | `30` | Number of stories to show |
| `--json` | — | Output as JSON array |

```bash
hncli top
hncli top --limit 10
hncli new --limit 5 --json
hncli ask --json | jq '.[0]'
```

## `item` — View a Story or Thread

```
hncli item <ID> [OPTIONS]
```

| Flag | Default | Description |
|------|---------|-------------|
| `-d, --depth <N>` | `3` | Levels of comment nesting to fetch |
| `-m, --max <N>` | `10` | Maximum comments to fetch per nesting level |
| `--json` | — | Output as JSON |

```bash
hncli item 43626047
hncli item 43626047 --depth 2 --max 5
hncli item 43626047 --json
```

### JSON schema

```json
{
  "id": 43626047,
  "type": "story",
  "title": "...",
  "url": "https://...",
  "by": "username",
  "score": 523,
  "time": 1775638422,
  "text": null,
  "total_comments": 142,
  "thread": [
    {
      "id": 43626100,
      "by": "commenter",
      "time": 1775639000,
      "text": "Comment text with HTML stripped.",
      "replies": [
        {
          "id": 43626200,
          "by": "replier",
          "time": 1775640000,
          "text": "Reply text.",
          "replies": []
        }
      ]
    }
  ]
}
```

## `user` — View a Profile

```
hncli user <USERNAME> [OPTIONS]
```

| Flag | Description |
|------|-------------|
| `--json` | Output as JSON |

```bash
hncli user pg
hncli user pg --json
```

### JSON schema

```json
{
  "id": "pg",
  "karma": 157316,
  "created": 1160418092,
  "about": "Bug fixer.",
  "submissions": 15565
}
```

## Story list JSON schema

All story list commands (`top`, `new`, `best`, `ask`, `show`, `jobs`) return a JSON array:

```json
[
  {
    "id": 47687273,
    "type": "story",
    "title": "Git commands I run before reading any code",
    "url": "https://piechowski.io/post/git-commands-before-reading-code/",
    "domain": "piechowski.io",
    "by": "grepsedawk",
    "score": 876,
    "comments": 192,
    "time": 1775638422
  }
]
```

## Examples

```bash
# Top 5 stories in the terminal
hncli top --limit 5

# Pipe top stories into jq
hncli top --json | jq '.[] | {title, domain, score}'

# Read a thread with shallow comments
hncli item 43626047 --depth 1 --max 20

# Full thread as JSON for LLM context
hncli item 43626047 --json --depth 3 --max 15

# Check a user's karma
hncli user pg --json | jq '.karma'

# Find highest-scored Ask HN posts
hncli ask --json | jq 'sort_by(-.score) | .[0:3] | .[] | .title'
```
