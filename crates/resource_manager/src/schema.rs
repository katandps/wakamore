use sqlx::SqlitePool;

use crate::Error;

const SCHEMA_VERSION: i64 = 1;

pub(crate) async fn initialize(pool: &SqlitePool) -> Result<(), Error> {
    let mut transaction = pool.begin().await?;
    let version: i64 = sqlx::query_scalar("PRAGMA user_version")
        .fetch_one(&mut *transaction)
        .await?;
    match version {
        0 => {
            sqlx::query(
                "CREATE TABLE songs (
                    root TEXT NOT NULL,
                    path TEXT NOT NULL,
                    title TEXT,
                    sub_title TEXT,
                    artist TEXT,
                    sub_artist TEXT,
                    genre TEXT,
                    PRIMARY KEY (root, path)
                )",
            )
            .execute(&mut *transaction)
            .await?;
            sqlx::query("PRAGMA user_version = 1")
                .execute(&mut *transaction)
                .await?;
        }
        SCHEMA_VERSION => {}
        other => return Err(Error::UnsupportedSchema(other)),
    }
    transaction.commit().await?;
    Ok(())
}
