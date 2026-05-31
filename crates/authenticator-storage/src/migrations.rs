// SPDX-License-Identifier: GPL-3.0-only

use libsql::{Connection, params};
use thiserror::Error;

pub const MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("../migrations/0001_initial.sql")),
    (
        2,
        include_str!("../migrations/0002_sync_metadata_indexes.sql"),
    ),
    (
        3,
        include_str!("../migrations/0003_pending_order_state.sql"),
    ),
];

#[derive(Debug, Error)]
pub enum MigrationError {
    #[error("libSQL migration error: {0}")]
    Libsql(#[from] libsql::Error),
}

pub async fn run_migrations(conn: &Connection) -> Result<(), MigrationError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY NOT NULL, applied_at INTEGER NOT NULL DEFAULT (unixepoch()));",
    )
    .await?;

    for (version, sql) in MIGRATIONS {
        if migration_applied(conn, *version).await? {
            continue;
        }
        let tx = conn.transaction().await?;
        tx.execute_batch(sql).await?;
        tx.execute(
            "INSERT INTO schema_migrations (version) VALUES (?1)",
            params![*version],
        )
        .await?;
        tx.commit().await?;
    }
    Ok(())
}

async fn migration_applied(conn: &Connection, version: i64) -> Result<bool, libsql::Error> {
    let mut rows = conn
        .query(
            "SELECT 1 FROM schema_migrations WHERE version = ?1 LIMIT 1",
            params![version],
        )
        .await?;
    Ok(rows.next().await?.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use libsql::Builder;

    #[tokio::test]
    async fn migrations_are_idempotent() {
        let db = Builder::new_local(":memory:").build().await.unwrap();
        let conn = db.connect().unwrap();
        run_migrations(&conn).await.unwrap();
        run_migrations(&conn).await.unwrap();

        let mut rows = conn
            .query("SELECT COUNT(*) FROM schema_migrations", ())
            .await
            .unwrap();
        let row = rows.next().await.unwrap().unwrap();
        let count: i64 = row.get(0).unwrap();
        assert_eq!(count, MIGRATIONS.len() as i64);
    }
}
