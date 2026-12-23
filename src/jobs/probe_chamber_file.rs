use std::io::{self, Cursor, Read};
use std::time::{Duration, Instant};

use laravel::http::client::{self, StreamedResponse};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::stream::TryStreamExt;
use laravel::task;
use sha2::{Digest, Sha256};
use zip::ZipArchive;

use crate::support::hex;

const FILE_URL: &str = "https://www.camara.leg.br/cotas/Ano-{year}.csv.zip";
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(80);
const MAX_ZIP_BYTES: usize = 50 * 1024 * 1024;
const MAX_CSV_BYTES: u64 = 300 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum ProbeError {
    #[error("the Chamber answered with status {0}")]
    Status(u16),
    #[error("the download took longer than {} seconds", DOWNLOAD_TIMEOUT.as_secs())]
    TimedOut,
    #[error("the ZIP is larger than {MAX_ZIP_BYTES} bytes")]
    ZipTooLarge,
    #[error("the CSV is larger than {0} bytes")]
    CsvTooLarge(u64),
    #[error("the ZIP must hold exactly one CSV, but it holds {0}")]
    CsvCount(usize),
    #[error("the ZIP can't be read: {0}")]
    InvalidZip(#[from] zip::result::ZipError),
    #[error("the CSV can't be read: {0}")]
    InvalidCsv(#[from] io::Error),
}

#[derive(Debug, PartialEq)]
pub struct FileDigest {
    pub bytes: u64,
    pub sha256: String,
}

/// Downloads a year's expense file to measure it, and discards the content.
#[derive(Queueable)]
pub struct ProbeChamberFile {
    pub year: u16,
}

#[job(tries = 1, timeout = 85.seconds())]
impl ProbeChamberFile {
    async fn handle(self) -> laravel::Result<()> {
        let started = Instant::now();
        let (status, content_type, zip) = within_limit(download(self.year)).await?;
        let download_ms = started.elapsed().as_millis();

        let zip_digest = FileDigest {
            bytes: zip.len() as u64,
            sha256: hex(&Sha256::digest(&zip)),
        };
        let csv_digest = task::spawn_blocking(move || digest_csv(&zip, MAX_CSV_BYTES)).await??;

        tracing::info!(
            year = self.year,
            status,
            content_type,
            zip_bytes = zip_digest.bytes,
            zip_sha256 = zip_digest.sha256,
            csv_bytes = csv_digest.bytes,
            csv_sha256 = csv_digest.sha256,
            download_ms,
            total_ms = started.elapsed().as_millis(),
            peak_memory = peak_memory().as_deref().unwrap_or("unavailable"),
            "Chamber file probed"
        );

        Ok(())
    }
}

/// The client's timeout applies to each chunk of a stream, so the whole download needs its own.
pub async fn within_limit<T>(download: impl Future<Output = laravel::Result<T>>) -> laravel::Result<T> {
    tokio::time::timeout(DOWNLOAD_TIMEOUT, download)
        .await
        .map_err(|_| ProbeError::TimedOut)?
}

async fn download(year: u16) -> laravel::Result<(u16, String, Vec<u8>)> {
    let response = client::get(FILE_URL.replace("{year}", &year.to_string()))
        .timeout(80.seconds())
        .stream()
        .await?;

    let status = response.status().as_u16();
    let content_type = response.header("Content-Type").unwrap_or("missing").to_owned();
    if status != 200 {
        tracing::warn!(year, status, content_type, "The Chamber refused the download");
        return Err(ProbeError::Status(status).into());
    }

    Ok((status, content_type, read_zip(response).await?))
}

async fn read_zip(response: StreamedResponse) -> laravel::Result<Vec<u8>> {
    let mut chunks = response.chunks();
    let mut zip = Vec::new();

    while let Some(chunk) = chunks.try_next().await? {
        if zip.len() + chunk.len() > MAX_ZIP_BYTES {
            return Err(ProbeError::ZipTooLarge.into());
        }
        zip.extend_from_slice(&chunk);
    }

    Ok(zip)
}

/// Decompresses the only CSV of a ZIP straight into its hash, without holding it in memory.
pub fn digest_csv(zip: &[u8], max_bytes: u64) -> Result<FileDigest, ProbeError> {
    let mut archive = ZipArchive::new(Cursor::new(zip))?;
    let mut csvs = Vec::new();
    for index in 0..archive.len() {
        if archive.by_index_raw(index)?.name()?.to_lowercase().ends_with(".csv") {
            csvs.push(index);
        }
    }
    let [index] = csvs[..] else {
        return Err(ProbeError::CsvCount(csvs.len()));
    };

    let mut csv = archive.by_index(index)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    let mut bytes = 0;

    loop {
        let read = csv.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        bytes += read as u64;
        if bytes > max_bytes {
            return Err(ProbeError::CsvTooLarge(max_bytes));
        }
        hasher.update(&buffer[..read]);
    }

    Ok(FileDigest {
        bytes,
        sha256: hex(&hasher.finalize()),
    })
}

/// The process's peak resident memory, which only Linux reports here.
fn peak_memory() -> Option<String> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;

    status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .map(|peak| peak.trim().to_owned())
}
