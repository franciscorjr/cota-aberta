use laravel::prelude::*;

use crate::http::handlers::{deputies, home, ranking};

pub fn routes(route: &mut Router) {
    route.get("/", home::show);
    route.get("/ranking", ranking::index);
    route.get("/deputados/{deputy}", deputies::show);

    route.fallback(async || laravel::abort(404));
}
