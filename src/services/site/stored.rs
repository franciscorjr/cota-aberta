//! Values kept in the cache, which the site can always do without.

use std::time::Duration;

use laravel::cache;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Reads a value from the cache or calculates it. A cache that fails, or that has something else in
/// the key, only makes the page slower.
pub async fn remember<T: Serialize + DeserializeOwned>(
    key: &str,
    lifetime: Duration,
    calculate: impl AsyncFnOnce() -> laravel::Result<T>,
) -> laravel::Result<T> {
    match cache::get::<T>(key).await {
        Ok(Some(value)) => return Ok(value),
        Ok(None) => {}
        Err(error) => laravel::report(error),
    }
    let value = calculate().await?;
    if let Err(error) = cache::put(key, &value, lifetime).await {
        laravel::report(error);
    }

    Ok(value)
}
