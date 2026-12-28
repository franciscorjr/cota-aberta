use laravel::axum::http::{Method, Uri};
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::config::site;
use crate::services::site::sharing::Site;

/// Sends whoever opens a page at another address of the hosting to the same page at `APP_URL`. The
/// target never comes from the request, which could have any host. The connectors go on working at
/// both addresses, and the health check is answered before this.
#[middleware]
pub async fn official_address(request: Request, next: Next) -> laravel::Result<Response> {
    let is_page = matches!(*request.method(), Method::GET | Method::HEAD) && request.path() != "/mcp";
    if !is_page || !laravel::config().section::<site::Site>().redirects_to_app_url {
        return Ok(next.run(request).await);
    }

    let site = Site::current();
    let official: Uri = site.absolute("/").parse()?;
    if official
        .host()
        .is_none_or(|host| host.eq_ignore_ascii_case(&request.host()))
    {
        return Ok(next.run(request).await);
    }

    let target = site.absolute(request.uri().path_and_query().map_or("/", |path| path.as_str()));
    // A visit inside of an open page can't follow a redirect to another address, and Inertia only
    // writes this answer inside of its own middleware...
    let response = if request.header("X-Inertia").is_some() {
        ().into_response()
            .with_status(409)
            .with_header("X-Inertia-Location", target)
    } else {
        Redirect::to(&target).permanent().into_response()
    };

    // One forged request must never decide where the others go...
    Ok(response.with_header("Cache-Control", "no-store"))
}
