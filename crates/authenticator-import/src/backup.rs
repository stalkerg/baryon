// SPDX-License-Identifier: GPL-3.0-only

use chrono::NaiveDate;
use std::path::PathBuf;

const PREFIX: &str = "Proton Authenticator_export_";
const SUFFIX: &str = ".json";
pub const AUTOMATIC_BACKUP_RETENTION: usize = 5;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BackupCandidate {
    pub path: PathBuf,
    pub file_name: String,
    pub date: NaiveDate,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BackupPlan {
    pub keep: Vec<BackupCandidate>,
    pub prune: Vec<BackupCandidate>,
}

pub fn automatic_backup_file_name(date: NaiveDate) -> String {
    format!("{PREFIX}{}{SUFFIX}", date.format("%Y-%m-%d"))
}

pub fn parse_backup_candidate(path: PathBuf) -> Option<BackupCandidate> {
    let file_name = path.file_name()?.to_str()?.to_string();
    let date_part = file_name.strip_prefix(PREFIX)?.strip_suffix(SUFFIX)?;
    let date = NaiveDate::parse_from_str(date_part, "%Y-%m-%d").ok()?;
    Some(BackupCandidate {
        path,
        file_name,
        date,
    })
}

pub fn plan_backup_pruning<I>(paths: I) -> BackupPlan
where
    I: IntoIterator<Item = PathBuf>,
{
    let mut candidates = paths
        .into_iter()
        .filter_map(parse_backup_candidate)
        .collect::<Vec<_>>();
    candidates.sort_by(|a, b| {
        b.date
            .cmp(&a.date)
            .then_with(|| b.file_name.cmp(&a.file_name))
    });
    let prune = candidates.split_off(candidates.len().min(AUTOMATIC_BACKUP_RETENTION));
    BackupPlan {
        keep: candidates,
        prune,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_filename_uses_expected_format() {
        let date = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        assert_eq!(
            automatic_backup_file_name(date),
            "Proton Authenticator_export_2026-06-01.json"
        );
    }

    #[test]
    fn pruning_keeps_latest_five_and_ignores_unrelated_files() {
        let paths = (1..=7)
            .map(|day| {
                PathBuf::from(automatic_backup_file_name(
                    NaiveDate::from_ymd_opt(2026, 6, day).unwrap(),
                ))
            })
            .chain([PathBuf::from("random.json")])
            .collect::<Vec<_>>();
        let plan = plan_backup_pruning(paths);
        assert_eq!(plan.keep.len(), 5);
        assert_eq!(plan.prune.len(), 2);
        assert_eq!(
            plan.keep[0].date,
            NaiveDate::from_ymd_opt(2026, 6, 7).unwrap()
        );
        assert_eq!(
            plan.prune[0].date,
            NaiveDate::from_ymd_opt(2026, 6, 2).unwrap()
        );
    }
}
