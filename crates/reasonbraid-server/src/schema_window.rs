//! The schema's rollback window (`PHASE-8.6.6.2`, ROADMAP §17.6).
//!
//! §17.6: *"Use expand/migrate/contract schema changes … destructive
//! contraction occurs only after compatibility windows and rollback points."*
//! `rb-server` applied its embedded migrations at boot with sqlx's defaults,
//! which refuse a database holding a migration the binary does not know, so
//! the previous binary could never start on a database the new one had
//! migrated: `scripts/rehearse_rollback.py` measured `VersionMissing(121)`
//! (`PHASE-8.6.6.1`). There was no window at all.
//!
//! Now a binary tolerates a database that is EXPANSIONS ahead of it: their
//! columns and tables are additive, which the `MIGRATION-EXPAND` gate holds every
//! new migration to (`scripts/check_migration_expand.py`), so the older code
//! still reads and writes what it knows. It refuses a database holding a
//! CONTRACTION it does not know, a migration whose file is named
//! `NNNN_contract_…`: that one removed or narrowed something this binary may
//! use, so a rollback across it is a restore, and the refusal says so.
//!
//! ⚠️ It reaches back only from the release that ships it: a binary built
//! before this module cannot learn to tolerate a newer schema.

use std::fmt;

use sqlx::PgPool;

pub use reasonbraid_core::schema_window::{is_contraction, judge, Ahead};

/// Why the boot's migration step did not complete.
#[derive(Debug)]
pub enum WindowError {
    /// The database is ahead of this binary by a contraction.
    Contraction(Vec<Ahead>),
    /// Reading the applied migrations failed.
    Read(sqlx::Error),
    /// Applying this binary's own migrations failed.
    Migrate(sqlx::migrate::MigrateError),
}

impl fmt::Display for WindowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Contraction(ahead) => f.write_str(
                &reasonbraid_core::schema_window::contraction_refusal("database", ahead),
            ),
            Self::Read(error) => write!(f, "reading the applied migrations failed: {error}"),
            Self::Migrate(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for WindowError {}

/// Apply this binary's migrations, tolerating expansions a newer binary
/// applied; returns them, for the boot to name.
pub async fn migrate(pool: &PgPool) -> Result<Vec<Ahead>, WindowError> {
    let mut migrator = sqlx::migrate!("../../migrations");
    let known: Vec<i64> = migrator.iter().map(|m| m.version).collect();
    let exists: bool =
        sqlx::query_scalar("SELECT to_regclass('public._sqlx_migrations') IS NOT NULL")
            .fetch_one(pool)
            .await
            .map_err(WindowError::Read)?;
    let applied: Vec<(i64, String)> = if exists {
        sqlx::query_as(
            "SELECT version, description FROM public._sqlx_migrations \
             WHERE success ORDER BY version",
        )
        .fetch_all(pool)
        .await
        .map_err(WindowError::Read)?
    } else {
        Vec::new()
    };
    let ahead = judge(&known, &applied).map_err(WindowError::Contraction)?;
    migrator.set_ignore_missing(true);
    migrator.run(pool).await.map_err(WindowError::Migrate)?;
    Ok(ahead)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rule itself is tested in `reasonbraid_core::schema_window`; this holds
    /// the server's refusal to it.
    #[test]
    fn the_servers_refusal_names_the_contraction_and_the_restore() {
        let refused = judge(&[1], &[(1, "a".into()), (2, "contract drop x".into())]).unwrap_err();
        let message = WindowError::Contraction(refused).to_string();
        assert!(
            message.starts_with("the database holds 1 migration(s)"),
            "{message}"
        );
        assert!(message.contains("0002 contract drop x"), "{message}");
    }
}
