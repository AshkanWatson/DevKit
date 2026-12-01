//! ADR 0011 engine tests: pause preserves partial bytes, resume continues
//! with a Range request and re-seeds SHA-256 over the whole artifact.
//! A controlled in-memory transport supplies fixed-size chunks — no network.

use std::path::Path;

use bytes::Bytes;
use devkit_download::{
    download_and_verify_with_pause, CancelToken, ChunkStream, DownloadError, DownloadHttp,
    DownloadRequest, PauseToken, Response,
};
use tempfile::TempDir;

struct FakeStream {
    data: Vec<u8>,
    position: usize,
    chunk: usize,
}

impl ChunkStream for FakeStream {
    async fn next_chunk(&mut self) -> Result<Option<Bytes>, DownloadError> {
        if self.position >= self.data.len() {
            return Ok(None);
        }
        let end = (self.position + self.chunk).min(self.data.len());
        let bytes = Bytes::copy_from_slice(&self.data[self.position..end]);
        self.position = end;
        Ok(Some(bytes))
    }
}

struct FakeTransport {
    data: Vec<u8>,
    chunk: usize,
}

impl DownloadHttp for FakeTransport {
    type Stream = FakeStream;

    async fn get(&self, url: &str) -> Result<Response<Self::Stream>, DownloadError> {
        devkit_download::http::validate_url(url)?;
        Ok(Response {
            content_length: Some(self.data.len() as u64),
            body: FakeStream {
                data: self.data.clone(),
                position: 0,
                chunk: self.chunk,
            },
        })
    }

    async fn get_range(
        &self,
        url: &str,
        start: u64,
    ) -> Result<Response<Self::Stream>, DownloadError> {
        devkit_download::http::validate_url(url)?;
        let start = start as usize;
        Ok(Response {
            content_length: Some((self.data.len() - start) as u64),
            body: FakeStream {
                data: self.data[start..].to_vec(),
                position: 0,
                chunk: self.chunk,
            },
        })
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn request(data: &[u8]) -> DownloadRequest {
    DownloadRequest {
        url: "http://127.0.0.1/artifact.bin".to_owned(),
        sha256_hex: sha256_hex(data),
        size_bytes: data.len() as u64,
    }
}

const URL: &str = "http://127.0.0.1/artifact.bin";

fn partial_bytes(destination: &Path) -> u64 {
    std::fs::metadata(destination.with_extension("part"))
        .map(|meta| meta.len())
        .unwrap_or(0)
}

#[tokio::test]
async fn pause_preserves_partial_bytes_and_resume_finishes_verification() {
    let data: Vec<u8> = (0..65_536).map(|index| (index % 251) as u8).collect();
    let transport = FakeTransport {
        data: data.clone(),
        chunk: 4096,
    };
    let directory = TempDir::new().unwrap();
    let destination = directory.path().join("artifact.bin");
    let pause = PauseToken::new();
    let seen = std::cell::Cell::new(0_u64);

    // Pause from the progress callback after the first chunk; the engine
    // checks the token at the next chunk boundary.
    let pause_on_progress = pause.clone();
    let error = download_and_verify_with_pause(
        &transport,
        &request(&data),
        &destination,
        &CancelToken::new(),
        &pause,
        false,
        |bytes| {
            seen.set(bytes);
            if bytes >= 4096 {
                pause_on_progress.pause();
            }
        },
    )
    .await
    .unwrap_err();
    assert!(matches!(error, DownloadError::Paused { bytes } if bytes == 4096));
    assert_eq!(partial_bytes(&destination), 4096, "partial bytes preserved");
    assert!(!destination.exists(), "no unverified destination yet");

    pause.resume();
    let downloaded = download_and_verify_with_pause(
        &transport,
        &request(&data),
        &destination,
        &CancelToken::new(),
        &pause,
        true,
        |_| {},
    )
    .await
    .unwrap();
    assert_eq!(downloaded.size_bytes, data.len() as u64);
    assert_eq!(downloaded.sha256_hex, sha256_hex(&data));
    assert_eq!(std::fs::read(&destination).unwrap(), data);
    assert_eq!(
        partial_bytes(&destination),
        0,
        "partial cleaned after success"
    );
    assert!(
        seen.get() >= 4096,
        "real cumulative byte events were emitted"
    );
    let _ = URL;
}

#[tokio::test]
async fn resume_falls_back_to_a_fresh_download_when_range_is_ignored() {
    // A transport that ignores Range and always serves the full body.
    struct NoRange(FakeTransport);
    impl DownloadHttp for NoRange {
        type Stream = FakeStream;
        async fn get(&self, url: &str) -> Result<Response<Self::Stream>, DownloadError> {
            self.0.get(url).await
        }
        async fn get_range(
            &self,
            url: &str,
            _start: u64,
        ) -> Result<Response<Self::Stream>, DownloadError> {
            // Wrong Content-Length forces the engine's honest fallback.
            let mut response = self.0.get(url).await?;
            response.content_length = Some(1);
            Ok(response)
        }
    }

    let data: Vec<u8> = (0..32_768).map(|index| (index % 251) as u8).collect();
    let transport = NoRange(FakeTransport {
        data: data.clone(),
        chunk: 8192,
    });
    let directory = TempDir::new().unwrap();
    let destination = directory.path().join("artifact.bin");
    // A stale partial file with wrong bytes must be discarded, never appended.
    std::fs::write(destination.with_extension("part"), b"STALE").unwrap();

    let downloaded = download_and_verify_with_pause(
        &transport,
        &request(&data),
        &destination,
        &CancelToken::new(),
        &PauseToken::new(),
        true,
        |_| {},
    )
    .await
    .unwrap();
    assert_eq!(std::fs::read(&destination).unwrap(), data);
    assert_eq!(downloaded.sha256_hex, sha256_hex(&data));
}
