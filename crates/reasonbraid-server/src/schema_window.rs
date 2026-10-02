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

/// A migration the database holds and this binary does not embed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ahead {
    pub version: i64,
    pub description: String,
}

impl fmt::Display for Ahead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04} {}", self.version, self.description)
    }
}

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
            Self::Contraction(ahead) => {
                let contractions: Vec<String> = ahead
                    .iter()
                    .filter(|a| is_contraction(&a.description))
                    .map(ToString::to_string)
                    .collect();
                write!(
                    f,
                    "the database holds {} migration(s) newer than this binary, and {} \
                     removed or narrowed what an older binary may use, so this binary \
                     cannot run on it: a rollback across a contraction is a restore \
                     (docs/runbooks/rollback-suspension-disaster-recovery.md)",
                    ahead.len(),
                    contractions.join(", ")
                )
            }
            Self::Read(error) => write!(f, "reading the applied migrations failed: {error}"),
            Self::Migrate(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for WindowError {}

/// sqlx records a migration's description from its file name, underscores as
/// spaces: `0130_contract_drop_x.sql` is `contract drop x`.
pub fn is_contraction(description: &str) -> bool {
    description.split_whitespace().next() == Some("contract")
}

/// The applied migrations this binary does not know, or every one of them when
/// any is a contraction, which closes the database to this binary.
pub fn judge(known: &[i64], applied: &[(i64, String)]) -> Result<Vec<Ahead>, Vec<Ahead>> {
    let ahead: Vec<Ahead> = applied
        .iter()
        .filter(|(version, _)| !known.contains(version))
        .map(|(version, description)| Ahead {
            version: *version,
            description: description.clone(),
        })
        .collect();
    if ahead.iter().any(|a| is_contraction(&a.description)) {
        Err(ahead)
    } else {
        Ok(ahead)
    }
}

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

    fn applied(rows: &[(i64, &str)]) -> Vec<(i64, String)> {
        rows.iter().map(|(v, d)| (*v, d.to_string())).collect()
    }

    #[test]
    fn a_database_this_binary_knows_is_not_ahead() {
        assert_eq!(judge(&[1, 2], &applied(&[(1, "a"), (2, "b")])), Ok(vec![]));
        assert_eq!(
            judge(&[1, 2], &applied(&[(1, "a")])),
            Ok(vec![]),
            "behind is migrated, not judged"
        );
    }

    #[test]
    fn expansions_ahead_are_tolerated_and_named() {
        assert_eq!(
            judge(&[1], &applied(&[(1, "a"), (2, "rehearsal expand column")])),
            Ok(vec![Ahead {
                version: 2,
                description: "rehearsal expand column".into()
            }])
        );
    }

    #[test]
    fn a_contraction_ahead_closes_the_database() {
        let refused = judge(
            &[1],
            &applied(&[
                (1, "a"),
                (2, "an expansion"),
                (3, "contract drop old column"),
            ]),
        )
        .expect_err("a contraction refuses");
        assert_eq!(refused.len(), 2, "every migration ahead is named");
        let message = WindowError::Contraction(refused).to_string();
        assert!(
            message.contains("0003 contract drop old column"),
            "{message}"
        );
        assert!(
            message.contains("a rollback across a contraction is a restore"),
            "{message}"
        );
    }

    #[test]
    fn only_a_leading_contract_word_is_a_contraction() {
        assert!(is_contraction("contract drop x"));
        assert!(!is_contraction("contractor rates"));
        assert!(!is_contraction("a contract column"));
    }
}
