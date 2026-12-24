use laravel::prelude::*;

use crate::http::handlers::card_images;

pub fn routes(route: &mut Router) {
    route.get("/cartoes/{mark}/site.png", card_images::site);
    route.get("/cartoes/{mark}/{deputy}/{period}/{file}", card_images::show);
}
