//! Injectable metadata HTTP seam (ADR 0009).
//!
//! Only official metadata endpoints are fetched here — never artifacts. The
//! same HTTPS/redirect policy as the download engine is enforced (ADR 0008),
//! and tests inject a fake so no test contacts a real host.

use std::time::Duration;

use devkit_download::http::{redirect_allowed, validate_url};
use reqwest::redirect::Attempt;

use crate::SourceError;

/// Reads official metadata (JSON/text) and optionally the declared size of an
/// artifact via HEAD. Injected so tests never touch the network.
#[async_trait::async_trait]
pub trait SourceHttp: Send + Sync {
    async fn get_text(&self, url: &str) -> Result<String, SourceError>;

    async fn head_length(&self, url: &str) -> Result<Option<u64>, SourceError>;
}

/// Production metadata client: reqwest over rustls (ADR 0002), HTTPS-only,
/// with the same narrow redirect allowlist as the download engine (ADR 0008).
pub struct ReqwestSourceHttp {
    client: reqwest::Client,
}

impl Default for ReqwestSourceHttp {
    fn default() -> Self {
        Self::new()
    }
}

impl ReqwestSourceHttp {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(60))
            .redirect(reqwest::redirect::Policy::custom(|attempt: Attempt| {
                let Some(original) = attempt.previous().first() else {
                    return attempt.stop();
                };
                match redirect_allowed(original, attempt.url(), attempt.previous().len()) {
                    Ok(()) => attempt.follow(),
                    Err(reason) => attempt.error(reason),
                }
            }))
            .build()
            .expect("reqwest client with rustls must build");
        Self { client }
    }
}

impl ReqwestSourceHttp {
    /// GitHub's API requires a User-Agent and applies a strict 60 req/hr
    /// unauthenticated limit. Add the required headers, and a token **only**
    /// for `api.github.com` so credentials never leak to other hosts.
    fn github_headers(
        &self,
        request: reqwest::RequestBuilder,
        url: &str,
    ) -> reqwest::RequestBuilder {
        if !url.starts_with("https://api.github.com/") {
            return request;
        }
        let mut request = request
            .header(reqwest::header::USER_AGENT, "DevKit")
            .header(reqwest::header::ACCEPT, "application/vnd.github+json");
        if let Ok(token) = std::env::var("GITHUB_TOKEN") {
            if !token.trim().is_empty() {
                request = request.bearer_auth(token.trim());
            }
        }
        request
    }
}

#[async_trait::async_trait]
impl SourceHttp for ReqwestSourceHttp {
    async fn get_text(&self, url: &str) -> Result<String, SourceError> {
        validate_url(url).map_err(|error| SourceError::Http(error.to_string()))?;
        let response = self
            .github_headers(self.client.get(url), url)
            .send()
            .await
            .map_err(|error| SourceError::Http(error.to_string()))?;
        response
            .error_for_status()
            .map_err(|error| SourceError::Http(error.to_string()))?
            .text()
            .await
            .map_err(|error| SourceError::Http(error.to_string()))
    }

    async fn head_length(&self, url: &str) -> Result<Option<u64>, SourceError> {
        validate_url(url).map_err(|error| SourceError::Http(error.to_string()))?;
        let response = self
            .github_headers(self.client.head(url), url)
            .send()
            .await
            .map_err(|error| SourceError::Http(error.to_string()))?;
        let response = response
            .error_for_status()
            .map_err(|error| SourceError::Http(error.to_string()))?;
        // For HEAD responses reqwest's `content_length()` reports the
        // (empty) body length, not the declared resource size. Read the
        // raw header, which is the authoritative Content-Length of the GET.
        Ok(response
            .headers()
            .get(reqwest::header::CONTENT_LENGTH)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u64>().ok()))
    }
}
