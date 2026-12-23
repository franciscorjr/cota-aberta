use laravel::prelude::*;

use crate::http::handlers::{home, ranking};

pub fn routes(route: &mut Router) {
    route.get("/", home::show);
    route.get("/ranking", ranking::index);

    route.fallback(async || laravel::abort(404));
}
