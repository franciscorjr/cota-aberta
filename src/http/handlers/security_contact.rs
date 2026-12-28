use laravel::config::Section;
use laravel::prelude::*;

use crate::config::site;
use crate::services::site::sharing::Site;

/// Where to report a security problem, as RFC 9116 defines. Without an address there is no file.
pub async fn show(settings: Section<site::Site>) -> laravel::Result<Response> {
    let email = settings.contact_email().ok_or_else(|| laravel::abort(404))?;
    let address = Site::current().absolute("/.well-known/security.txt");
    // It always has the same six months ahead, because the settings are read each time...
    let expires = laravel::time::today().saturating_add(6.months());

    Ok(format!(
        "Contact: mailto:{email}\nExpires: {expires}T00:00:00Z\nPreferred-Languages: pt\nCanonical: {address}\n"
    )
    .with_header("Content-Type", "text/plain; charset=utf-8"))
}
