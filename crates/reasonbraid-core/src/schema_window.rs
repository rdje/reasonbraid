//! The schema's rollback window, as a pure judgement (`PHASE-8.6.6.2`,
//! `PHASE-8.6.6.4`, ROADMAP §17.6).
//!
//! A binary meets a database another binary migrated: the server its
//! PostgreSQL, a node its SQLite journal. sqlx's default refused any database
//! holding a migration the binary did not embed, so no binary could roll back
//! (`VersionMissing(121)` for the server, `VersionMissing(5)` for the node,
//! measured by `scripts/rehearse_rollback.py`). The rule, one definition for both:
//! a database that is EXPANSIONS ahead is tolerated and named; one holding a
//! CONTRACTION this binary does not know, a migration whose file is named
//! `NNNN_contract_…`, is refused, since a rollback across it is a restore.
//! `scripts/check_migration_expand.py` (`MIGRATION-EXPAND`) holds every new
//! migration to being one or the other. The callers read the applied migrations
//! and run their own migrator; this only judges.

use std::fmt;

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

/// The refusal, in words an operator can act on.
pub fn contraction_refusal(what: &str, ahead: &[Ahead]) -> String {
    let contractions: Vec<String> = ahead
        .iter()
        .filter(|a| is_contraction(&a.description))
        .map(ToString::to_string)
        .collect();
    format!(
        "the {what} holds {} migration(s) newer than this binary, and {} removed or \
         narrowed what an older binary may use, so this binary cannot run on it: a \
         rollback across a contraction is a restore \
         (docs/runbooks/rollback-suspension-disaster-recovery.md)",
        ahead.len(),
        contractions.join(", ")
    )
}

/// The log line for a database that is expansions ahead.
pub fn expansions_notice(what: &str, ahead: &[Ahead]) -> String {
    let named: Vec<String> = ahead.iter().map(ToString::to_string).collect();
    format!(
        "the {what} is {} migration(s) ahead of this binary, all expansions ({}); \
         running on it under ROADMAP §17.6's expand rule",
        ahead.len(),
        named.join(", ")
    )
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
        let ahead = judge(&[1], &applied(&[(1, "a"), (2, "rehearsal expand column")])).unwrap();
        assert_eq!(
            expansions_notice("database", &ahead),
            "the database is 1 migration(s) ahead of this binary, all expansions \
             (0002 rehearsal expand column); running on it under ROADMAP §17.6's expand rule"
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
        assert_eq!(refused.len(), 2, "every migration ahead is counted");
        let message = contraction_refusal("journal", &refused);
        assert!(
            message.starts_with("the journal holds 2 migration(s)"),
            "{message}"
        );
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
