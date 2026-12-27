use laravel::http::middleware::{LimitBody, Timeout};
use laravel::prelude::*;

use crate::http::handlers::questions;
use crate::http::middleware;
use crate::services::ask::asking::LONGEST_REQUEST;

pub fn routes(route: &mut Router) {
    route.middleware(middleware::questions).group(|route| {
        route.get("/perguntar", questions::show);
        route
            .post("/perguntar", questions::store)
            .middleware(LimitBody::bytes(questions::MAX_BODY_BYTES))
            .middleware(Timeout::after(LONGEST_REQUEST));
    });
}
