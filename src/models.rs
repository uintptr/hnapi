use serde::Deserialize;

/// A Hacker News item: story, comment, job, poll, or poll option.
///
/// All fields except `id` are optional because the HN API uses a single flat
/// structure for every item type; fields that don't apply to a given type are
/// simply absent from the JSON response.
#[allow(dead_code)]
#[derive(Debug, Deserialize, Clone, PartialEq)]
pub struct Item {
    /// Unique item identifier.
    pub id: u64,
    /// Item type: `"story"`, `"comment"`, `"job"`, `"poll"`, or `"pollopt"`.
    #[serde(rename = "type")]
    pub item_type: Option<String>,
    /// Username of the author.
    pub by: Option<String>,
    /// Unix timestamp of creation time.
    pub time: Option<u64>,
    /// `true` if the item has been deleted.
    pub deleted: Option<bool>,
    /// `true` if the item has been killed (spam/abuse).
    pub dead: Option<bool>,
    /// HTML-encoded body text (comments, Ask HN posts, etc.).
    pub text: Option<String>,
    /// ID of the parent item (for comments).
    pub parent: Option<u64>,
    /// Ranked list of child comment IDs.
    pub kids: Option<Vec<u64>>,
    /// URL for story items.
    pub url: Option<String>,
    /// Current vote score.
    pub score: Option<i64>,
    /// Title of the story, job, or poll.
    pub title: Option<String>,
    /// Poll-option IDs associated with a poll.
    pub parts: Option<Vec<u64>>,
    /// Total number of comments in the thread.
    pub descendants: Option<i64>,
}

/// A Hacker News user account.
#[derive(Debug, Deserialize)]
pub struct User {
    /// Case-sensitive username.
    pub id: String,
    /// Unix timestamp when the account was created.
    pub created: u64,
    /// Cumulative karma score.
    pub karma: i64,
    /// Optional HTML-encoded user bio.
    pub about: Option<String>,
    /// IDs of all items submitted by this user, newest first.
    pub submitted: Option<Vec<u64>>,
}

/// A comment item together with its recursively fetched children.
pub struct CommentTree {
    /// The comment item itself.
    pub item: Item,
    /// Fetched child comments, limited by depth and max-per-node settings.
    pub children: Vec<CommentTree>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_story_item() {
        let json = r#"{
            "id": 42,
            "type": "story",
            "by": "testuser",
            "time": 1000000,
            "score": 123,
            "title": "Hello World",
            "url": "https://example.com",
            "descendants": 5,
            "kids": [1, 2, 3]
        }"#;
        let item: Item = serde_json::from_str(json).unwrap();
        assert_eq!(item.id, 42);
        assert_eq!(item.title.as_deref(), Some("Hello World"));
        assert_eq!(item.score, Some(123));
        assert_eq!(item.descendants, Some(5));
        assert_eq!(item.kids.as_deref(), Some(&[1u64, 2, 3][..]));
    }

    #[test]
    fn deserializes_null_item_as_none() {
        let item: Option<Item> = serde_json::from_str("null").unwrap();
        assert!(item.is_none());
    }

    #[test]
    fn deserializes_user() {
        let json = r#"{
            "id": "pg",
            "created": 1160418111,
            "karma": 157316,
            "about": "Bug fixer.",
            "submitted": [1, 2]
        }"#;
        let user: User = serde_json::from_str(json).unwrap();
        assert_eq!(user.id, "pg");
        assert_eq!(user.karma, 157316);
        assert_eq!(user.submitted.as_deref(), Some(&[1u64, 2][..]));
    }
}
