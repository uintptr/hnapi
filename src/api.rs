use crate::error::HnError;
use crate::models::{CommentTree, Item, User};
use async_recursion::async_recursion;
use futures::future::join_all;
use std::time::Duration;

const DEFAULT_BASE_URL: &str = "https://hacker-news.firebaseio.com/v0";

/// Async client for the Hacker News Firebase REST API.
pub struct HnClient {
    client: reqwest::Client,
    /// Base URL without a trailing slash, e.g. `"https://hacker-news.firebaseio.com/v0"`.
    /// Exposed as a field so tests can override it with a mockito server URL.
    base_url: String,
}

impl HnClient {
    /// Create a new client pointed at the live Hacker News API.
    ///
    /// # Errors
    ///
    /// Returns [`HnError::Network`] if the underlying `reqwest` client cannot
    /// be initialised (e.g. invalid TLS configuration).
    pub fn new() -> Result<Self, HnError> {
        Self::with_base_url(DEFAULT_BASE_URL)
    }

    /// Create a client pointed at a custom base URL.
    ///
    /// Intended for use in tests that point to a `mockito` server.
    ///
    /// # Arguments
    ///
    /// * `base_url` - Base URL without a trailing slash.
    ///
    /// # Errors
    ///
    /// Returns [`HnError::Network`] if the `reqwest` client cannot be built.
    pub fn with_base_url(base_url: &str) -> Result<Self, HnError> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .user_agent("hncli/0.1.0")
            .build()?;
        Ok(Self {
            client,
            base_url: base_url.to_owned(),
        })
    }

    /// Fetch a list of item IDs from a named collection endpoint.
    ///
    /// # Arguments
    ///
    /// * `endpoint` - Path segment, e.g. `"topstories"`.
    ///
    /// # Errors
    ///
    /// Returns [`HnError::Network`] on request or deserialisation failure.
    async fn get_ids(&self, endpoint: &str) -> Result<Vec<u64>, HnError> {
        let url = format!("{}/{}.json", self.base_url, endpoint);
        let ids: Vec<u64> = self.client.get(&url).send().await?.json().await?;
        Ok(ids)
    }

    /// Fetch up to 500 IDs of the current top stories.
    ///
    /// # Errors
    ///
    /// Returns [`HnError::Network`] on request failure.
    pub async fn top_stories(&self) -> Result<Vec<u64>, HnError> {
        self.get_ids("topstories").await
    }

    /// Fetch up to 500 IDs of the most recently submitted stories.
    ///
    /// # Errors
    ///
    /// Returns [`HnError::Network`] on request failure.
    pub async fn new_stories(&self) -> Result<Vec<u64>, HnError> {
        self.get_ids("newstories").await
    }

    /// Fetch up to 500 IDs of the highest-scored stories.
    ///
    /// # Errors
    ///
    /// Returns [`HnError::Network`] on request failure.
    pub async fn best_stories(&self) -> Result<Vec<u64>, HnError> {
        self.get_ids("beststories").await
    }

    /// Fetch up to 200 IDs of the current Ask HN posts.
    ///
    /// # Errors
    ///
    /// Returns [`HnError::Network`] on request failure.
    pub async fn ask_stories(&self) -> Result<Vec<u64>, HnError> {
        self.get_ids("askstories").await
    }

    /// Fetch up to 200 IDs of the current Show HN posts.
    ///
    /// # Errors
    ///
    /// Returns [`HnError::Network`] on request failure.
    pub async fn show_stories(&self) -> Result<Vec<u64>, HnError> {
        self.get_ids("showstories").await
    }

    /// Fetch up to 200 IDs of the current job postings.
    ///
    /// # Errors
    ///
    /// Returns [`HnError::Network`] on request failure.
    pub async fn job_stories(&self) -> Result<Vec<u64>, HnError> {
        self.get_ids("jobstories").await
    }

    /// Fetch a single item by ID.
    ///
    /// Returns `None` when the HN API returns JSON `null` (item not found or
    /// not yet propagated).
    ///
    /// # Arguments
    ///
    /// * `id` - The numeric item ID.
    ///
    /// # Errors
    ///
    /// Returns [`HnError::Network`] on request or deserialisation failure.
    pub async fn get_item(&self, id: u64) -> Result<Option<Item>, HnError> {
        let url = format!("{}/item/{}.json", self.base_url, id);
        let item: Option<Item> = self.client.get(&url).send().await?.json().await?;
        Ok(item)
    }

    /// Fetch multiple items concurrently, preserving the original ID order.
    ///
    /// Network errors and deleted/dead items are silently dropped so that the
    /// caller always receives a clean, displayable list.
    ///
    /// # Arguments
    ///
    /// * `ids` - Slice of item IDs to fetch in parallel.
    pub async fn get_items(&self, ids: &[u64]) -> Vec<Item> {
        // Rust's `join_all` runs all futures concurrently and returns results
        // in submission order, so rankings are preserved even though responses
        // may arrive out of order.
        let futures: Vec<_> = ids.iter().map(|&id| self.get_item(id)).collect();
        join_all(futures)
            .await
            .into_iter()
            .filter_map(|r| r.ok().flatten())
            .filter(|item| !item.deleted.unwrap_or(false) && !item.dead.unwrap_or(false))
            .collect()
    }

    /// Fetch a user profile by username.
    ///
    /// Returns `None` if the username does not exist.
    ///
    /// # Arguments
    ///
    /// * `username` - Case-sensitive HN username.
    ///
    /// # Errors
    ///
    /// Returns [`HnError::Network`] on request failure.
    pub async fn get_user(&self, username: &str) -> Result<Option<User>, HnError> {
        let url = format!("{}/user/{}.json", self.base_url, username);
        let user: Option<User> = self.client.get(&url).send().await?.json().await?;
        Ok(user)
    }

    /// Recursively fetch a comment and its children as a tree.
    ///
    /// All children at the same depth level are fetched concurrently.
    /// Returns `None` if the item is deleted, dead, or missing.
    ///
    /// # Arguments
    ///
    /// * `id`           - ID of the root comment.
    /// * `depth`        - Levels of nesting to fetch (1 = root only, no children).
    /// * `max_children` - Maximum number of child comments to load per node.
    #[async_recursion]
    pub async fn fetch_comment_tree(
        &self,
        id: u64,
        depth: usize,
        max_children: usize,
    ) -> Option<CommentTree> {
        if depth == 0 {
            return None;
        }

        let item = self.get_item(id).await.ok()??;

        if item.deleted.unwrap_or(false) || item.dead.unwrap_or(false) {
            return None;
        }

        // Only recurse when there are more levels to fetch.
        let children = if depth > 1 {
            // `take` avoids index-based slicing and is idiomatic for limiting
            // iteration without allocating a temporary slice.
            let kid_ids: Vec<u64> = item
                .kids
                .as_deref()
                .unwrap_or(&[])
                .iter()
                .copied()
                .take(max_children)
                .collect();

            let child_futures: Vec<_> = kid_ids
                .iter()
                .map(|&kid_id| self.fetch_comment_tree(kid_id, depth - 1, max_children))
                .collect();

            join_all(child_futures)
                .await
                .into_iter()
                .flatten()
                .collect()
        } else {
            vec![]
        };

        Some(CommentTree { item, children })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn get_item_returns_parsed_story() {
        let mut server = mockito::Server::new_async().await;
        let _mock = server
            .mock("GET", "/item/1.json")
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(
                r#"{"id":1,"type":"story","by":"user","time":1000000,
                   "score":100,"title":"Test Story","descendants":0}"#,
            )
            .create_async()
            .await;

        let client = HnClient::with_base_url(&server.url()).expect("client builds");
        let item = client.get_item(1).await.expect("request succeeds");

        let item = item.expect("item is present");
        assert_eq!(item.id, 1);
        assert_eq!(item.title.as_deref(), Some("Test Story"));
        assert_eq!(item.score, Some(100));
    }

    #[tokio::test]
    async fn get_item_returns_none_for_null_response() {
        let mut server = mockito::Server::new_async().await;
        let _mock = server
            .mock("GET", "/item/999.json")
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body("null")
            .create_async()
            .await;

        let client = HnClient::with_base_url(&server.url()).expect("client builds");
        let item = client.get_item(999).await.expect("request succeeds");
        assert!(item.is_none());
    }

    #[tokio::test]
    async fn get_items_filters_dead_items() {
        let mut server = mockito::Server::new_async().await;
        let _live = server
            .mock("GET", "/item/1.json")
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(
                r#"{"id":1,"type":"story","by":"u","time":1000,"score":10,
                   "title":"Live","descendants":0}"#,
            )
            .create_async()
            .await;
        let _dead = server
            .mock("GET", "/item/2.json")
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(
                r#"{"id":2,"type":"story","dead":true,"by":"u","time":1000,
                   "score":1,"title":"Dead","descendants":0}"#,
            )
            .create_async()
            .await;

        let client = HnClient::with_base_url(&server.url()).expect("client builds");
        let items = client.get_items(&[1, 2]).await;

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, 1);
    }

    #[tokio::test]
    async fn get_user_returns_parsed_user() {
        let mut server = mockito::Server::new_async().await;
        let _mock = server
            .mock("GET", "/user/pg.json")
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(r#"{"id":"pg","created":1160418111,"karma":157316,"about":"Bug fixer."}"#)
            .create_async()
            .await;

        let client = HnClient::with_base_url(&server.url()).expect("client builds");
        let user = client.get_user("pg").await.expect("request succeeds");

        let user = user.expect("user is present");
        assert_eq!(user.id, "pg");
        assert_eq!(user.karma, 157316);
    }
}
