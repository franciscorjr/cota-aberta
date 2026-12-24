use laravel::http::{Next, middleware};
use laravel::prelude::*;

/// The most bytes a file system takes in a name. The longest address of the site is much shorter.
const MAX_PATH: usize = 255;

/// Refuses addresses that no page has and that go wrong further on: looking for a file with a name
/// that is too long fails, a redirect to `//name` leads to another site, and one to an address with
/// raw accents can't be written in a header.
#[middleware]
pub async fn plain_addresses(request: Request, next: Next) -> laravel::Result<Response> {
    let path = request.path();
    let is_plain = path.len() <= MAX_PATH && !path.starts_with("//") && request.uri().to_string().is_ascii();
    laravel::abort_unless(is_plain, 400)?;

    Ok(next.run(request).await)
}
