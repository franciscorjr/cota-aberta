use std::sync::Arc;
use std::time::Instant;

use laravel::db::{self, AssertSqlSafe, Transaction, values};
use laravel::{storage, task};
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;

use super::errors::{ImportError, Rejection};
use super::limits::limit_statements;
use super::reader::{self, Expense, FileDigest, MAX_CSV_BYTES};
use super::runs::{self, Alert, Run, RunNotActive, RunStatus};
use super::validation::{self, Content, Totals, TypeRows};
use super::{chamber, errors, snapshots};
use crate::support::{hex, peak_memory};

/// Blocks read ahead of the database. The file never accumulates in memory.
const BLOCKS_AHEAD: usize = 2;
/// How long to wait for `expenses` before giving up, because the site's reads queue behind it.
pub const LOCK_TIMEOUT: &str = "5s";

struct SourceFile {
    year: i32,
    zip: Arc<Vec<u8>>,
    zip_sha256: String,
    csv: FileDigest,
}

impl SourceFile {
    fn archive_path(&self) -> String {
        format!("chamber/expenses/{}/{}.zip", self.year, self.csv.sha256)
    }
}

/// Imports the Chamber's file for a year, or reuses the import that already holds it.
pub async fn import(run_id: i64, year: i32) -> laravel::Result<()> {
    let started = Instant::now();
    let run = runs::find(run_id).await?;
    if run.status != RunStatus::Running {
        return Err(RunNotActive(run_id).into());
    }

    let zip = match chamber::download(year).await {
        Err(ImportError::Status { status: 404, .. }) if snapshots::may_lack(&run, year).await? => {
            return skip(run_id, year).await;
        }
        zip => Arc::new(zip?),
    };
    let download_ms = started.elapsed().as_millis();
    let zip_sha256 = hex(&Sha256::digest(zip.as_slice()));
    let csv = match task::spawn_blocking({
        let zip = Arc::clone(&zip);
        move || reader::digest_csv(&zip, MAX_CSV_BYTES)
    })
    .await?
    {
        Ok(csv) => csv,
        Err(rejection) => {
            record_rejection(run_id, year, &zip_sha256, zip.len(), None, &rejection).await?;
            return Err(ImportError::Rejected { year, rejection }.into());
        }
    };
    let file = SourceFile {
        year,
        zip,
        zip_sha256,
        csv,
    };

    if reuse(run_id, &file).await? {
        tracing::info!(
            run_id,
            year,
            csv_sha256 = file.csv.sha256,
            download_ms,
            "Expense file already imported"
        );
        return Ok(());
    }

    archive(&file).await?;

    let totals = match load(&run, &file).await {
        Ok(totals) => totals,
        Err(error) => {
            if let Some(ImportError::Rejected { rejection, .. }) = error.downcast_ref() {
                record_rejection(run_id, year, &file.zip_sha256, file.zip.len(), Some(&file), rejection).await?;
            }
            return Err(error);
        }
    };

    tracing::info!(
        run_id,
        year,
        csv_sha256 = file.csv.sha256,
        rows = totals.rows,
        used_cents = totals.used_cents,
        download_ms,
        total_ms = started.elapsed().as_millis(),
        peak_memory = peak_memory().as_deref().unwrap_or("unavailable"),
        "Expense file imported"
    );

    Ok(())
}

/// Goes on without a new year's file that doesn't exist yet.
async fn skip(run_id: i64, year: i32) -> laravel::Result<()> {
    tracing::warn!(run_id, year, "The file of the new year doesn't exist yet");

    db::transaction(async |_| {
        runs::lock_active(run_id).await?;
        runs::alert(run_id, &Alert::MissingFile { year }).await
    })
    .await
}

async fn reuse(run_id: i64, file: &SourceFile) -> laravel::Result<bool> {
    let (year, csv_sha256) = (file.year, &file.csv.sha256);

    db::transaction(async |_| {
        limit_statements().await?;
        runs::lock_active(run_id).await?;
        let import_id: Option<i64> = db::query!(
            "SELECT id FROM imports WHERE year = {year} AND csv_sha256 = {csv_sha256} AND status = 'ready' FOR SHARE"
        )
        .select_one_as()
        .await?;
        if let Some(import_id) = import_id {
            assign(run_id, year, import_id).await?;
        }

        Ok(import_id.is_some())
    })
    .await
}

/// Keeps the original as proof of the source. Its name is its content, so it is written only once.
async fn archive(file: &SourceFile) -> Result<(), ImportError> {
    let path = file.archive_path();
    let store = async {
        if !storage::exists(&path).await? {
            storage::put(&path, file.zip.as_slice()).await?;
        }
        Ok::<_, laravel::Error>(())
    };

    store.await.map_err(|error| ImportError::Archive {
        year: file.year,
        reason: error.to_string(),
    })
}

/// Loads the file into a table of its own and attaches it to `expenses` at the very end, because
/// creating it as a partition would block the site's reads until the load is over.
async fn load(run: &Run, file: &SourceFile) -> laravel::Result<Totals> {
    let (run_id, year) = (run.id, file.year);

    db::transaction(async |tx| {
        let failed = |action: &str| {
            let action = action.to_owned();
            move |error: laravel::Error| ImportError::database(year, action, &error)
        };

        limit_statements().await?;
        let import_id: i64 = db::query!("SELECT nextval('imports_id_seq')")
            .select_one_as()
            .await
            .map_err(failed("numbering the import"))?
            .unwrap_or_default();
        let table = partition_name(import_id);

        // The check lets PostgreSQL attach the table without scanning its rows...
        execute(
            tx,
            format!(
                "CREATE TABLE {table}
                 (LIKE expenses INCLUDING DEFAULTS, CONSTRAINT {table}_import_check CHECK (import_id = {import_id}))"
            ),
        )
        .await
        .map_err(failed("creating the table"))?;

        let read_rows = store_rows(file, import_id, &table).await?;

        for statement in [
            format!("ALTER TABLE {table} ADD PRIMARY KEY (import_id, row_number)"),
            format!("CREATE INDEX ON {table} (deputy_id, year, month)"),
            format!("CREATE INDEX ON {table} (supplier_document, year DESC, month DESC, issued_at DESC NULLS LAST)"),
        ] {
            execute(tx, statement).await.map_err(failed("creating the indexes"))?;
        }

        let totals = stored_totals(tx, &table).await.map_err(failed("adding up the rows"))?;
        let types = type_rows(tx, &table).await.map_err(failed("counting the types"))?;
        let content = Content { totals, types };
        let current = snapshots::current_content(year)
            .await
            .map_err(failed("reading the current version"))?;
        validation::check(run, year, &file.csv.sha256, read_rows, &content, current.as_ref())
            .map_err(|rejection| ImportError::Rejected { year, rejection })?;

        runs::lock_active(run_id).await?;
        record_ready(import_id, file, &totals)
            .await
            .map_err(failed("recording the import"))?;
        assign(run_id, year, import_id)
            .await
            .map_err(failed("recording the import"))?;
        for alert in validation::alerts(year, &content, current.as_ref()) {
            tracing::warn!(run_id, year, ?alert, "The expense file needs attention");
            runs::alert(run_id, &alert).await?;
        }

        execute(tx, format!("SET LOCAL lock_timeout = '{LOCK_TIMEOUT}'"))
            .await
            .map_err(failed("limiting the wait for locks"))?;
        execute(
            tx,
            format!("ALTER TABLE expenses ATTACH PARTITION {table} FOR VALUES IN ({import_id})"),
        )
        .await
        .map_err(failed("attaching the table"))?;

        Ok(totals)
    })
    .await
}

/// Reads and masks the file on a blocking thread while its rows are stored, block by block.
async fn store_rows(file: &SourceFile, import_id: i64, table: &str) -> laravel::Result<i32> {
    let year = file.year;
    let zip = Arc::clone(&file.zip);
    let (sender, mut blocks) = mpsc::channel(BLOCKS_AHEAD);
    let reading =
        task::spawn_blocking(move || reader::read_expenses(&zip, year, |block| sender.blocking_send(block).is_ok()));

    while let Some(block) = blocks.recv().await {
        insert(table, import_id, year, block).await?;
    }

    Ok(reading
        .await?
        .map_err(|rejection| ImportError::Rejected { year, rejection })?)
}

async fn insert(table: &str, import_id: i64, year: i32, block: Vec<Expense>) -> Result<(), ImportError> {
    let (first, last) = match (block.first(), block.last()) {
        (Some(first), Some(last)) => (first.row_number, last.row_number),
        _ => return Ok(()),
    };
    let rows: Vec<_> = block
        .into_iter()
        .map(|expense| {
            values! {
                import_id: import_id,
                row_number: expense.row_number,
                deputy_id: expense.deputy_id,
                holder_name: expense.holder_name,
                state: expense.state,
                party: expense.party,
                year: expense.year,
                month: expense.month,
                category_code: expense.category_code,
                category_name: expense.category_name,
                subcategory_code: expense.subcategory_code,
                subcategory_name: expense.subcategory_name,
                supplier_name: expense.supplier_name,
                supplier_document: expense.supplier_document,
                document_number: expense.document_number,
                document_type: expense.document_type,
                issued_at: expense.issued_at,
                document_cents: expense.document_cents,
                rejected_cents: expense.rejected_cents,
                net_cents: expense.net_cents,
                refunded_cents: expense.refunded_cents,
                used_cents: expense.used_cents,
                route: expense.route,
                source_document_id: expense.source_document_id,
                source_url: expense.source_url,
            }
        })
        .collect();

    db::table(table)
        .insert(rows)
        .await
        .map_err(|error| ImportError::database(year, format!("storing rows {first} to {last}"), &error))?;

    Ok(())
}

async fn stored_totals(tx: &mut Transaction<'_>, table: &str) -> laravel::Result<Totals> {
    let row = tx
        .query(AssertSqlSafe(format!(
            "SELECT count(*)::integer AS rows, coalesce(sum(used_cents), 0)::bigint AS used_cents FROM {table}"
        )))
        .select_one()
        .await?
        .ok_or_else(|| laravel::Error::msg("the totals query returned no row"))?;

    Ok(Totals {
        rows: row.try_get("rows")?,
        used_cents: row.try_get("used_cents")?,
    })
}

async fn type_rows(tx: &mut Transaction<'_>, table: &str) -> laravel::Result<TypeRows> {
    let rows: Vec<(i32, i64)> = tx
        .query(AssertSqlSafe(format!(
            "SELECT category_code, count(*) FROM {table} GROUP BY category_code"
        )))
        .select_as()
        .await?;

    Ok(rows.into_iter().collect())
}

async fn record_ready(import_id: i64, file: &SourceFile, totals: &Totals) -> laravel::Result<()> {
    let (year, zip_sha256, zip_bytes) = (file.year, &file.zip_sha256, file.zip.len() as i64);
    let (csv_sha256, csv_bytes) = (&file.csv.sha256, file.csv.bytes as i64);
    let (row_count, used_cents, archive_path) = (totals.rows, totals.used_cents, file.archive_path());
    let collected_at = laravel::now().timestamp();

    db::query!(
        "INSERT INTO imports (id, year, zip_sha256, csv_sha256, zip_bytes, csv_bytes, row_count, used_cents,
                              archive_path, status, collected_at)
         VALUES ({import_id}, {year}, {zip_sha256}, {csv_sha256}, {zip_bytes}, {csv_bytes}, {row_count}, {used_cents},
                 {archive_path}, 'ready', {collected_at})"
    )
    .insert()
    .await?;

    Ok(())
}

async fn record_rejection(
    run_id: i64,
    year: i32,
    zip_sha256: &str,
    zip_bytes: usize,
    file: Option<&SourceFile>,
    rejection: &Rejection,
) -> laravel::Result<()> {
    let zip_bytes = zip_bytes as i64;
    let csv_sha256 = file.map(|file| file.csv.sha256.as_str());
    let csv_bytes = file.map(|file| file.csv.bytes as i64);
    let archive_path = file.map(SourceFile::archive_path);
    let errors::Rejection { rule, detail } = rejection;
    let collected_at = laravel::now().timestamp();

    db::transaction(async |_| {
        runs::lock_active(run_id).await?;
        db::query!(
            "INSERT INTO imports (year, zip_sha256, csv_sha256, zip_bytes, csv_bytes, archive_path, status,
                                  rejected_rule, reason, collected_at)
             VALUES ({year}, {zip_sha256}, {csv_sha256}, {zip_bytes}, {csv_bytes}, {archive_path}, 'rejected',
                     {rule}, {detail}, {collected_at})"
        )
        .insert()
        .await?;

        Ok(())
    })
    .await
}

/// Records which import holds the year's data in this run.
async fn assign(run_id: i64, year: i32, import_id: i64) -> laravel::Result<()> {
    db::query!(
        "INSERT INTO ingestion_run_imports (run_id, year, import_id) VALUES ({run_id}, {year}, {import_id})
         ON CONFLICT (run_id, year) DO UPDATE SET import_id = excluded.import_id"
    )
    .insert()
    .await?;

    Ok(())
}

pub fn partition_name(import_id: i64) -> String {
    format!("expenses_{import_id}")
}

/// Runs a statement built only from numbers and constants.
async fn execute(tx: &mut Transaction<'_>, sql: String) -> laravel::Result<()> {
    tx.query(AssertSqlSafe(sql)).statement().await?;

    Ok(())
}
