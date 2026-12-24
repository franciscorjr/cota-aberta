#[path = "support/sessions.rs"]
mod sessions;

use app::services::ingestion::runs::{self, Alert, RunNotActive, RunStatus};
use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use std::time::Duration;

#[laravel::test]
async fn only_one_run_is_active(_app: Application) -> laravel::Result<()> {
    let first = runs::start(None).await?.unwrap();

    assert_eq!(runs::start(None).await?, None);

    assert!(runs::finish(first, RunStatus::Unchanged, None).await?);
    assert!(runs::start(None).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn a_run_expires_after_ninety_minutes(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    let expired = runs::start(None).await?.unwrap();

    app.travel(90.minutes());
    assert_eq!(runs::start(None).await?, None);

    app.travel(1.minutes());
    let next = runs::start(None).await?.unwrap();

    assert_eq!(runs::find(expired).await?.status, RunStatus::Failed);
    assert_eq!(runs::find(next).await?.status, RunStatus::Running);
    assert!(runs::lock_active(expired).await.unwrap_err().is::<RunNotActive>());
    assert!(!runs::finish(expired, RunStatus::Published, None).await?);
    assert_eq!(runs::find(expired).await?.status, RunStatus::Failed);

    Ok(())
}

#[laravel::test]
async fn alerts_accumulate(_app: Application) -> laravel::Result<()> {
    let run = runs::start(None).await?.unwrap();
    let alerts = [
        Alert::MissingFile { year: 2027 },
        Alert::UnknownCategories {
            year: 2026,
            codes: vec![777],
        },
    ];

    for alert in &alerts {
        runs::alert(run, alert).await?;
    }

    assert_eq!(runs::find(run).await?.alerts, alerts);

    Ok(())
}

#[tokio::test]
async fn two_sessions_never_run_at_the_same_time() {
    let app = sessions::committed_app("one_run").await;

    let started = app
        .scope(async || tokio::join!(runs::start(None), runs::start(None), runs::start(None)))
        .await;

    let started = [started.0, started.1, started.2].map(Result::unwrap);
    assert_eq!(started.iter().flatten().count(), 1);
}

#[tokio::test]
async fn a_locked_run_cannot_expire_before_its_transaction_ends() {
    let app = sessions::committed_app("locked_run").await;

    app.scope(async || {
        let run = runs::start(None).await.unwrap().unwrap();
        db::query!("UPDATE ingestion_runs SET started_at = started_at - interval '90 minutes'")
            .update()
            .await
            .unwrap();
        let (locked, wait) = tokio::sync::oneshot::channel();

        let publish = db::transaction(async |_| {
            runs::lock_active(run).await?;
            locked.send(()).unwrap();
            tokio::time::sleep(Duration::from_millis(300)).await;

            runs::finish(run, RunStatus::Published, None).await
        });
        let expire = async {
            wait.await.unwrap();

            runs::start(None).await
        };
        let (published, next) = tokio::join!(publish, expire);

        assert!(published.unwrap());
        assert!(next.unwrap().is_some());
        assert_eq!(runs::find(run).await.unwrap().status, RunStatus::Published);
    })
    .await;
}
