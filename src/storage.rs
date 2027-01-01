//! Where kept fridge photos go: a private Supabase Storage bucket.
//!
//! Only this service holds the key that can write or read the bucket. The
//! app never sees a stored photo's path or a link to it.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

mod error_code;
#[cfg(test)]
mod tests;

pub type StoreFuture<'a> = Pin<Box<dyn Future<Output = Result<(), StoreError>> + Send + 'a>>;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("no photo storage is configured")]
    NotConfigured,
    #[error("the photo storage failed")]
    Failed,
}

pub trait PhotoStore: Send + Sync {
    fn is_configured(&self) -> bool;
    fn put<'a>(&'a self, file: StoredFile<'a>) -> StoreFuture<'a>;
    fn delete<'a>(&'a self, paths: &'a [String]) -> StoreFuture<'a>;
}

/// A file to store at a path in the bucket.
pub struct StoredFile<'a> {
    pub path: &'a str,
    pub bytes: Vec<u8>,
    pub mime_type: &'a str,
}

/// No bucket configured: scanned photos are not kept.
pub struct NoStore;

impl PhotoStore for NoStore {
    fn is_configured(&self) -> bool {
        false
    }

    fn put<'a>(&'a self, _file: StoredFile<'a>) -> StoreFuture<'a> {
        Box::pin(async { Err(StoreError::NotConfigured) })
    }

    fn delete<'a>(&'a self, _paths: &'a [String]) -> StoreFuture<'a> {
        Box::pin(async { Err(StoreError::NotConfigured) })
    }
}

pub struct SupabaseStore {
    http: reqwest::Client,
    /// `https://<project>.supabase.co/storage/v1/object/<bucket>`
    bucket_url: String,
    secret_key: String,
}

impl SupabaseStore {
    pub fn new(project_url: &str, bucket: &str, secret_key: String) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder().timeout(Duration::from_secs(30)).build()?;
        let base = project_url.trim_end_matches('/');
        let bucket_url = format!("{base}/storage/v1/object/{bucket}");
        Ok(SupabaseStore { http, bucket_url, secret_key })
    }

    fn authorized(&self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        request.header("apikey", &self.secret_key).bearer_auth(&self.secret_key)
    }
}

impl PhotoStore for SupabaseStore {
    fn is_configured(&self) -> bool {
        true
    }

    fn put<'a>(&'a self, file: StoredFile<'a>) -> StoreFuture<'a> {
        let request = self.http.post(format!("{}/{}", self.bucket_url, file.path));
        let request = self.authorized(request).header("content-type", file.mime_type).body(file.bytes);
        Box::pin(send("put", request))
    }

    fn delete<'a>(&'a self, paths: &'a [String]) -> StoreFuture<'a> {
        let request = self.http.delete(&self.bucket_url);
        let request = self.authorized(request).json(&serde_json::json!({ "prefixes": paths }));
        Box::pin(send("delete", request))
    }
}

/// Sends a storage request. A failure is logged with the operation, the HTTP status and Supabase's error code, never
/// with the answer's body.
async fn send(operation: &'static str, request: reqwest::RequestBuilder) -> Result<(), StoreError> {
    let Ok(response) = request.send().await else {
        log_failure(operation, None, "storage_unreachable");
        return Err(StoreError::Failed);
    };
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }
    let body = response.bytes().await.unwrap_or_default();
    log_failure(operation, Some(status.as_u16()), error_code::refusal_code(&body));
    Err(StoreError::Failed)
}

#[expect(clippy::cognitive_complexity, reason = "tracing's macro expands into branches no reader sees")]
fn log_failure(operation: &'static str, status: Option<u16>, error_code: &'static str) {
    tracing::warn!(operation, status, error_code, "photo storage request failed");
}
