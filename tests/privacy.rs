#[path = "support/chamber.rs"]
mod chamber;
#[path = "support/logs.rs"]
mod logs;
#[path = "support/sessions.rs"]
mod sessions;

use app::jobs::import_year::ImportYear;
use app::services::ingestion::errors::ImportError;
use app::services::ingestion::runs;
use chamber::{CARD, DEPUTY_CPF, PASSENGER, SUPPLIER_CPF, row, serve};
use laravel::testing::prelude::*;
use laravel::{db, storage};

async fn text(sql: &'static str) -> String {
    db::default_connection()
        .unwrap()
        .query(sql)
        .select_one_as()
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn personal_data_never_reaches_the_database_or_the_logs() {
    let app = sessions::committed_app("privacy").await;
    let logs = logs::Logs::default();
    // This file holds a single test, so every thread's logs belong to it...
    tracing::subscriber::set_global_default(logs.clone()).unwrap();
    let good = row(&[
        ("txtFornecedor", "FULANA INVENTADA 12345678909"),
        ("txtCNPJCPF", "123.456.789/09  -"),
        ("txtNumero", "NF 123.456.789-09"),
        ("txtTrecho", "AAA/BBB 12345678909"),
    ]);
    let secret = format!("{SUPPLIER_CPF} {PASSENGER} {CARD}");

    app.scope(async || {
        let _disk = storage::fake("local").unwrap();
        let run_id = runs::start(None).await.unwrap().unwrap();
        {
            let _http = serve(&[(2025, std::slice::from_ref(&good))]);
            app.job(ImportYear { run_id, year: 2025 }).await.assert_succeeded();
        }
        assert_eq!(
            text("SELECT concat_ws('|', supplier_name, supplier_document, document_number, route) FROM expenses").await,
            "FULANA INVENTADA ***.456.789-**|***.456.789-**|NF ***.456.789-**|AAA/BBB ***.456.789-**"
        );

        // Every column that can be rejected gets the personal data, one at a time...
        for column in [
            "ideCadastro",
            "numSubCota",
            "indTipoDocumento",
            "datEmissao",
            "vlrDocumento",
            "vlrLiquido",
            "vlrGlosa",
            "vlrRestituicao",
            "numMes",
            "numAno",
            "txtCNPJCPF",
        ] {
            let _http = serve(&[(2025, &[good.clone(), row(&[(column, &secret)])])]);
            let result = app.job(ImportYear { run_id, year: 2025 }).await;
            result.assert_failed_with::<ImportError>();
            assert_clean(column, &format!("{0} {0:?}", result.error().unwrap()));
        }
        // ...and so does a value that only the database refuses.
        let _http = serve(&[(2025, &[row(&[("sgPartido", &format!("{secret}\0"))])])]);
        let result = app.job(ImportYear { run_id, year: 2025 }).await;
        result.assert_failed_with::<ImportError>();
        assert_clean("database", &format!("{0} {0:?}", result.error().unwrap()));
        assert!(result.error().unwrap().to_string().contains("storing rows 1 to 1"));

        for (table, content) in [
            (
                "expenses",
                text("SELECT coalesce(string_agg(t::text, ' '), '') FROM expenses t").await,
            ),
            ("imports", text("SELECT string_agg(t::text, ' ') FROM imports t").await),
            (
                "runs",
                text("SELECT string_agg(t::text, ' ') FROM ingestion_runs t").await,
            ),
        ] {
            assert_clean(table, &content);
        }
    })
    .await;

    assert!(logs.text().contains("Expense file imported"));
    assert_clean("logs", &logs.text());
}

fn assert_clean(place: &str, text: &str) {
    for secret in [DEPUTY_CPF, SUPPLIER_CPF, "123.456.789", PASSENGER, CARD] {
        assert!(!text.contains(secret), "{place} contains {secret}");
    }
}
