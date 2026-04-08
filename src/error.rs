use thiserror::Error;

/// All errors that can be produced by the Hacker News API client.
#[derive(Debug, Error)]
pub enum HnError {
    /// An underlying HTTP or network error from `reqwest`.
    #[error("network error: {0}")]
    Network(#[from] reqwest::Error),
}
