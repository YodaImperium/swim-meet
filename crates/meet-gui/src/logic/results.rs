//! Writing results into the model (upsert per entry).

use meet_core::model::{EntryId, Meet, ResultRecord, ResultStatus, SwimTime};

/// Save (or overwrite) the result of `entry_id`. Splits are left untouched
/// when overwriting an existing result.
pub fn save_result(
    meet: &mut Meet,
    entry_id: u32,
    status: ResultStatus,
    final_time: Option<SwimTime>,
) {
    if let Some(existing) = meet.results.iter_mut().find(|r| r.entry_id.0 == entry_id) {
        existing.status = status;
        existing.final_time = final_time;
    } else {
        meet.results.push(ResultRecord {
            entry_id: EntryId(entry_id),
            status,
            final_time,
            splits: Vec::new(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::testutil::meet_with_seeds;
    use meet_core::model::DqCode;

    #[test]
    fn save_inserts_then_overwrites() {
        let mut meet = meet_with_seeds(&[60_000, 61_000]);
        save_result(
            &mut meet,
            0,
            ResultStatus::Official,
            Some(SwimTime { millis: 59_000 }),
        );
        assert_eq!(meet.results.len(), 1);
        save_result(&mut meet, 0, ResultStatus::Dns, None);
        assert_eq!(meet.results.len(), 1); // overwritten, not duplicated
        assert!(matches!(meet.results[0].status, ResultStatus::Dns));
        assert_eq!(meet.results[0].final_time, None);
        save_result(
            &mut meet,
            1,
            ResultStatus::Disqualified(DqCode("X".into())),
            None,
        );
        assert_eq!(meet.results.len(), 2);
    }
}
