use laravel::prelude::*;

use super::ask;
use crate::http::handlers::{
    comparison, connection, deputies, deputy_expenses, deputy_sharing, home, methodology, ranking, suppliers,
};

pub fn routes(route: &mut Router) {
    route.get("/", home::show);
    route.get("/metodologia", methodology::show);
    route.get("/conectar-ia", connection::show);
    route.get("/ranking", ranking::index);
    route.get("/comparar", comparison::show);
    route.get("/deputados/{deputy}", deputies::show);
    route.get("/deputados/{deputy}/despesas", deputy_expenses::index);
    route.get("/deputados/{deputy}/compartilhar", deputy_sharing::show);
    route.get("/fornecedores/{cnpj}", suppliers::show);
    route.get("/fornecedores/{start}/{end}", suppliers::show_with_slash);

    ask::routes(route);

    route.fallback(async || laravel::abort(404));
}
