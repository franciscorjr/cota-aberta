use laravel::prelude::*;

use crate::http::handlers::{search_engines, security_contact};

pub fn routes(route: &mut Router) {
    route.get("/robots.txt", search_engines::robots);
    route.get("/sitemap.xml", search_engines::sitemap);
    route.get("/.well-known/security.txt", security_contact::show);
}
