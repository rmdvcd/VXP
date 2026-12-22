use serde::{Deserialize, Serialize};

use crate::model::CoreError;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Revisioned<T> {
    pub revision: u64,
    pub value: T,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Conflict<T> {
    pub expected_revision: u64,
    pub actual_revision: u64,
    pub current: T,
}

pub fn ensure_revision(expected: u64, actual: u64) -> Result<(), CoreError> {
    if expected == actual {
        Ok(())
    } else {
        Err(CoreError::RevisionConflict { expected, actual })
    }
}

pub fn next_revision(current: u64) -> u64 {
    current.saturating_add(1)
}

pub fn revisions_conflict(local: u64, remote: u64) -> bool {
    local != remote
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_revision_is_accepted() {
        assert!(ensure_revision(4, 4).is_ok());
    }

    #[test]
    fn different_revision_is_a_conflict() {
        let error = ensure_revision(4, 5).unwrap_err();
        assert!(matches!(
            error,
            CoreError::RevisionConflict {
                expected: 4,
                actual: 5
            }
        ));
        assert!(revisions_conflict(4, 5));
        assert!(!revisions_conflict(4, 4));
    }

    #[test]
    fn revision_increments_without_wrapping() {
        assert_eq!(next_revision(0), 1);
        assert_eq!(next_revision(u64::MAX), u64::MAX);
    }
}
