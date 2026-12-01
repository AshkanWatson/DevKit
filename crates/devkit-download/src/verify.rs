//! The download-and-verify engine (security model §3/§4).
//!
//! Order matters and is fixed: stream to a `.part` staging file → check
//! declared size → verify SHA-256 → rename into place. Only verified bytes
//! ever reach the destination; any failure removes the partial file and
//! the caller retries with a fresh staging directory.

use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::cancel::{CancelToken, PauseToken};
use crate::error::DownloadError;
use crate::http::{validate_url, ChunkStream, DownloadHttp};

/// A manifest artifact download declaration (schemas/package.schema.json
/// `artifacts[]`). `sha256` must be a 64-hex digest; `size_bytes` is the
/// declared size.
pub struct DownloadRequest {
    pub url: String,
    pub sha256_hex: String,
    pub size_bytes: u64,
}

/// A verified artifact. `path` is the caller-provided destination.
#[derive(Debug)]
pub struct Downloaded {
    pub path: PathBuf,
    pub sha256_hex: String,
    pub size_bytes: u64,
}

/// Hard size cap: declared size plus the larger of a 10% safety margin
/// and 64 KiB of headroom (security model §3.4).
fn hard_limit(declared: u64) -> u64 {
    declared.saturating_add((declared / 10).max(64 * 1024))
}

/// Parses and validates a 64-hex SHA-256 declaration.
fn parse_digest(sha256_hex: &str) -> Result<[u8; 32], DownloadError> {
    let hex = sha256_hex.trim();
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(DownloadError::BadChecksumSpec(hex.to_owned()));
    }
    let mut digest = [0u8; 32];
    for (index, byte) in digest.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16)
            .map_err(|_| DownloadError::BadChecksumSpec(hex.to_owned()))?;
    }
    Ok(digest)
}

/// Downloads `request` into `destination` (staging directory) and verifies
/// it. The partial file is `destination.part` and is renamed only after
/// verification succeeds. Any failure removes the partial file.
pub async fn download_and_verify<T: DownloadHttp>(
    transport: &T,
    request: &DownloadRequest,
    destination: &Path,
    cancel: &CancelToken,
) -> Result<Downloaded, DownloadError> {
    download_and_verify_with_progress(transport, request, destination, cancel, |_| {}).await
}

/// Same engine with a real progress callback (P3-03): invoked after every
/// chunk with the cumulative number of downloaded bytes. The callback runs
/// between chunk boundaries — it must stay cheap and never block. It
/// receives raw byte counts; fraction/percent math (and the
/// no-fake-percentages rule) is the job layer's responsibility.
///
/// The resulting future is `Send` when `F` is; the P3-03 job runner calls
/// this on a per-job current-thread runtime, where a callback holding
/// thread-local state (e.g. a SQLite connection) is fine.
pub async fn download_and_verify_with_progress<T, F>(
    transport: &T,
    request: &DownloadRequest,
    destination: &Path,
    cancel: &CancelToken,
    on_progress: F,
) -> Result<Downloaded, DownloadError>
where
    T: DownloadHttp,
    F: FnMut(u64),
{
    let mut on_progress = on_progress;
    download_inner(
        transport,
        request,
        destination,
        cancel,
        &PauseToken::default(),
        false,
        &mut on_progress,
    )
    .await
}

/// Pause/resume variant (ADR 0011). `resume = true` continues the preserved
/// `<destination>.part` with an HTTP Range request; `pause` is checked at
/// every chunk boundary and a pause preserves the partial bytes.
pub async fn download_and_verify_with_pause<T, F>(
    transport: &T,
    request: &DownloadRequest,
    destination: &Path,
    cancel: &CancelToken,
    pause: &PauseToken,
    resume: bool,
    on_progress: F,
) -> Result<Downloaded, DownloadError>
where
    T: DownloadHttp,
    F: FnMut(u64),
{
    let mut on_progress = on_progress;
    download_inner(
        transport,
        request,
        destination,
        cancel,
        pause,
        resume,
        &mut on_progress,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn download_inner<T, F>(
    transport: &T,
    request: &DownloadRequest,
    destination: &Path,
    cancel: &CancelToken,
    pause: &PauseToken,
    resume: bool,
    on_progress: &mut F,
) -> Result<Downloaded, DownloadError>
where
    T: DownloadHttp,
    F: FnMut(u64),
{
    if cancel.is_cancelled() {
        return Err(DownloadError::Cancelled);
    }
    // URL policy is enforced here for every transport, not only reqwest.
    validate_url(&request.url)?;
    let expected = parse_digest(&request.sha256_hex)?;

    let partial = destination.with_extension("part");
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|source| DownloadError::IoAtPath {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    // A genuine resume continues bytes already written to `.part`; every
    // other call starts fresh and truncates any stale partial file.
    let resume_from = if resume {
        fs::metadata(&partial)
            .ok()
            .map(|meta| meta.len())
            .unwrap_or(0)
    } else {
        0
    };
    let result = download_loop(
        transport,
        request,
        destination,
        &partial,
        cancel,
        pause,
        resume_from,
        expected,
        on_progress,
    )
    .await;
    match result {
        Ok(downloaded) => Ok(downloaded),
        // ADR 0011: a pause is not a failure — keep the partial bytes so
        // resume can continue them.
        Err(error @ DownloadError::Paused { .. }) => Err(error),
        Err(error) => {
            // Discard partial bytes on every other failure: a checksum
            // mismatch is never extracted or executed (security model §4),
            // and a cancelled download leaves nothing behind.
            let _ = fs::remove_file(&partial);
            Err(error)
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn download_loop<T, F>(
    transport: &T,
    request: &DownloadRequest,
    destination: &Path,
    partial: &Path,
    cancel: &CancelToken,
    pause: &PauseToken,
    resume_from: u64,
    expected: [u8; 32],
    on_progress: &mut F,
) -> Result<Downloaded, DownloadError>
where
    T: DownloadHttp,
    F: FnMut(u64),
{
    let mut resume_from = resume_from;
    let response = if resume_from > 0 {
        let ranged = transport.get_range(&request.url, resume_from).await?;
        if ranged.content_length == Some(request.size_bytes.saturating_sub(resume_from)) {
            ranged
        } else {
            // The server ignored Range. Restart honestly from zero instead
            // of appending bytes from the wrong offset.
            let _ = fs::remove_file(partial);
            resume_from = 0;
            transport.get(&request.url).await?
        }
    } else {
        transport.get(&request.url).await?
    };

    // Content-Length cross-check when the server declares one. On a resume
    // the response only carries the remaining bytes.
    let expected_length = request.size_bytes.saturating_sub(resume_from);
    if let Some(content_length) = response.content_length {
        if content_length != expected_length {
            return Err(DownloadError::SizeMismatch {
                declared: expected_length,
                actual: content_length,
            });
        }
    }

    let limit = hard_limit(request.size_bytes);
    let mut hasher = Sha256::new();
    let mut size = resume_from;
    let mut file = if resume_from > 0 {
        // Seed the digest with the exact preserved bytes so the final
        // checksum still covers the whole artifact (ADR 0011 §4).
        let existing = fs::read(partial).map_err(|source| DownloadError::IoAtPath {
            path: partial.to_path_buf(),
            source,
        })?;
        hasher.update(&existing);
        use std::io::Write;
        let mut open = fs::OpenOptions::new()
            .append(true)
            .open(partial)
            .map_err(|source| DownloadError::IoAtPath {
                path: partial.to_path_buf(),
                source,
            })?;
        open.flush().map_err(|source| DownloadError::IoAtPath {
            path: partial.to_path_buf(),
            source,
        })?;
        open
    } else {
        fs::File::create(partial).map_err(|source| DownloadError::IoAtPath {
            path: partial.to_path_buf(),
            source,
        })?
    };

    let mut body = response.body;
    while let Some(chunk) = body.next_chunk().await? {
        if cancel.is_cancelled() {
            return Err(DownloadError::Cancelled);
        }
        if pause.is_paused() {
            use std::io::Write;
            file.flush().map_err(|source| DownloadError::IoAtPath {
                path: partial.to_path_buf(),
                source,
            })?;
            return Err(DownloadError::Paused { bytes: size });
        }
        size = size.saturating_add(chunk.len() as u64);
        if size > limit {
            return Err(DownloadError::SizeLimitExceeded {
                declared: request.size_bytes,
                limit,
                actual: size,
            });
        }
        hasher.update(&chunk);
        use std::io::Write;
        file.write_all(&chunk)
            .map_err(|source| DownloadError::IoAtPath {
                path: partial.to_path_buf(),
                source,
            })?;
        on_progress(size);
    }

    if size != request.size_bytes {
        return Err(DownloadError::SizeMismatch {
            declared: request.size_bytes,
            actual: size,
        });
    }

    let actual = hasher.finalize();
    if actual.as_slice() != expected {
        return Err(DownloadError::ChecksumMismatch {
            expected: hex_of(&expected),
            actual: hex_of(&actual),
        });
    }

    drop(file);
    fs::rename(partial, destination).map_err(|source| DownloadError::IoAtPath {
        path: destination.to_path_buf(),
        source,
    })?;

    Ok(Downloaded {
        path: destination.to_path_buf(),
        sha256_hex: hex_of(&actual),
        size_bytes: size,
    })
}

fn hex_of(digest: &[u8]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hard_limit_gives_ten_percent_margin_and_minimum_headroom() {
        assert_eq!(hard_limit(0), 64 * 1024);
        // Small declared sizes still get the 64 KiB minimum headroom.
        assert_eq!(hard_limit(1000), 1000 + 64 * 1024);
        assert_eq!(hard_limit(1024), 1024 + 64 * 1024);
        assert_eq!(hard_limit(1_000_000), 1_100_000);
    }

    #[test]
    fn parse_digest_accepts_64_hex_and_rejects_other_shapes() {
        let digest = parse_digest(&"a".repeat(64)).unwrap();
        assert_eq!(digest, [0xaa; 32]);
        assert!(matches!(
            parse_digest("aa"),
            Err(DownloadError::BadChecksumSpec(_))
        ));
        assert!(matches!(
            parse_digest(&"g".repeat(64)),
            Err(DownloadError::BadChecksumSpec(_))
        ));
    }
}
