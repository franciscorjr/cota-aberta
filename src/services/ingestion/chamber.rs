use std::time::Duration;

use laravel::http::client::{self, StreamedResponse};
use laravel::prelude::*;
use laravel::stream::TryStreamExt;

use super::errors::ImportError;

const FILE_URL: &str = "https://www.camara.leg.br/cotas/Ano-{year}.csv.zip";
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(80);
const MAX_ZIP_BYTES: usize = 50 * 1024 * 1024;

/// Downloads a year's expense file.
pub async fn download(year: i32) -> Result<Vec<u8>, ImportError> {
    within_limit(year, fetch(year)).await
}

/// The client's timeout applies to each chunk of a stream, so the whole download needs its own.
pub async fn within_limit<T>(
    year: i32,
    download: impl Future<Output = Result<T, ImportError>>,
) -> Result<T, ImportError> {
    tokio::time::timeout(DOWNLOAD_TIMEOUT, download)
        .await
        .map_err(|_| ImportError::TimedOut { year })?
}

async fn fetch(year: i32) -> Result<Vec<u8>, ImportError> {
    let response = client::get(FILE_URL.replace("{year}", &year.to_string()))
        .timeout(80.seconds())
        .stream()
        .await
        .map_err(|error| connection_error(year, &error))?;

    match response.status().as_u16() {
        200 => read(year, response).await,
        status => Err(ImportError::Status { year, status }),
    }
}

async fn read(year: i32, response: StreamedResponse) -> Result<Vec<u8>, ImportError> {
    let mut chunks = response.chunks();
    let mut zip = Vec::new();

    while let Some(chunk) = chunks
        .try_next()
        .await
        .map_err(|error| connection_error(year, &error))?
    {
        if zip.len() + chunk.len() > MAX_ZIP_BYTES {
            return Err(ImportError::ZipTooLarge {
                year,
                limit: MAX_ZIP_BYTES,
            });
        }
        zip.extend_from_slice(&chunk);
    }

    Ok(zip)
}

fn connection_error(year: i32, error: &client::Error) -> ImportError {
    if error.is_timeout() {
        ImportError::TimedOut { year }
    } else {
        ImportError::Connection { year }
    }
}
