use laravel::prelude::*;

use crate::http::handlers::{comparison, deputies, deputy_expenses, home, ranking};

pub fn routes(route: &mut Router) {
    route.get("/", home::show);
    route.get("/ranking", ranking::index);
    route.get("/comparar", comparison::show);
    route.get("/deputados/{deputy}", deputies::show);
    route.get("/deputados/{deputy}/despesas", deputy_expenses::index);

    route.fallback(async || laravel::abort(404));
}
