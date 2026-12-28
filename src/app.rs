use laravel::cookie::EncryptCookies;
use laravel::foundation::ApplicationBuilder;
use laravel::head::{Head, OgType, TwitterCard};
use laravel::http::middleware::{HandleCors, PreventRequestForgery};
use laravel::session::StartSession;
use laravel::{Application, inertia};

use crate::http::middleware::{
    HandleInertiaRequests, official_address, page_cache, plain_addresses, secure_pages, with_page_limits,
};
use crate::routes;
use crate::services::build::Build;
use crate::services::site::error_titles::{ERROR_TITLES, OTHER_ERROR_TITLE, error_title};

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_routing(|routing, _| {
            // The images, the files for programs and the MCP server have no session, cookie, Inertia or cached HTML...
            routing
                .web(routes::web::routes)
                .routes(routes::cards::routes)
                .routes(routes::files::routes)
                .routes(routes::mcp::routes)
                .health("/up");
        })
        .with_head(|head, config| {
            head.defaults(
                Head::new()
                    .og_type(OgType::Website)
                    .og_site_name(&config.app.name)
                    .og_locale("pt_BR")
                    .twitter_card(TwitterCard::SummaryLargeImage),
            );
            // The networks already show the name of the site...
            let error = |title| Head::new().title(title).og_title(title);
            head.errors(error(OTHER_ERROR_TITLE));
            for (status, title) in ERROR_TITLES {
                head.error(status, error(title));
            }
        })
        .with_views(|views, _| {
            views.minijinja(|environment| environment.add_function("error_title", error_title));
        })
        .with_middleware(|middleware, _| {
            middleware
                .remove::<HandleCors>()
                .prepend(plain_addresses)
                .prepend(secure_pages)
                .append(official_address)
                .web(|web| {
                    // Without cookies there is nothing for another site to forge. The only form checks where it
                    // came from by itself...
                    web.remove::<StartSession>()
                        .remove::<EncryptCookies>()
                        .remove::<PreventRequestForgery>()
                        // The page cache must wrap Inertia, which renders after route middleware...
                        .prepend(page_cache)
                        .append(inertia::middleware(HandleInertiaRequests));
                });
        })
        .with_errors(|errors, _| {
            errors.respond(|response, _error, _request| with_page_limits(response));
        })
        .booted(async |app| {
            app.resolve::<Build>().await?;

            Ok(())
        })
}

pub fn create() -> Application {
    configure().create()
}
