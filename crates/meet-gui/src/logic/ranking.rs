//! Event ranking: sort an event's entries by result (official times first,
//! then DQ/DNS/DNF, then no result). Ties share a place.

use meet_core::model::{Entry, Meet, ResultRecord, ResultStatus};

pub struct RankedEntry<'a> {
    pub place: Option<usize>,
    pub entry: &'a Entry,
    pub result: Option<&'a ResultRecord>,
}

fn status_rank(r: &ResultRecord) -> u32 {
    match &r.status {
        ResultStatus::Official => 0,
        ResultStatus::Disqualified(_) => 1,
        ResultStatus::Dns => 2,
        ResultStatus::Dnf => 3,
    }
}

fn sort_key(it: &RankedEntry) -> (u32, u32) {
    match it.result {
        Some(r) => match (&r.status, r.final_time) {
            (ResultStatus::Official, Some(t)) => (0, t.millis),
            _ => (status_rank(r) + 1, u32::MAX),
        },
        None => (u32::MAX, u32::MAX),
    }
}

/// Rank the entries of `event_id`. Official results sort by final time
/// (ties share a place); DQ/DNS/DNF follow, then entries without a result.
pub fn rank_event(meet: &Meet, event_id: u32) -> Vec<RankedEntry<'_>> {
    let mut items: Vec<RankedEntry> = meet
        .entries
        .iter()
        .filter(|e| e.event_id.0 == event_id)
        .map(|entry| {
            let result = meet.results.iter().find(|r| r.entry_id.0 == entry.id.0);
            RankedEntry {
                place: None,
                entry,
                result,
            }
        })
        .collect();

    items.sort_by_key(sort_key);

    // Assign places to official finishers (competition ranking: ties share a
    // place and the next place skips, e.g. 1, 1, 3).
    let mut place = 0;
    let mut finishers = 0;
    let mut last_time: Option<u32> = None;
    for it in &mut items {
        if let Some(r) = it.result
            && let (ResultStatus::Official, Some(t)) = (&r.status, r.final_time)
        {
            finishers += 1;
            if last_time != Some(t.millis) {
                place = finishers;
            }
            last_time = Some(t.millis);
            it.place = Some(place);
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::testutil::meet_with_results;
    use meet_core::model::{DqCode, ResultStatus};

    #[test]
    fn ranks_by_time_with_tie_and_non_finishers_last() {
        let meet = meet_with_results(vec![
            (Some(61_000), ResultStatus::Official),
            (Some(60_000), ResultStatus::Official),
            (Some(60_000), ResultStatus::Official), // tie with entry 1
            (None, ResultStatus::Dns),
            (None, ResultStatus::Disqualified(DqCode("X".into()))),
        ]);
        let ranked = rank_event(&meet, 0);
        assert_eq!(ranked[0].entry.id.0, 1);
        assert_eq!(ranked[0].place, Some(1));
        assert_eq!(ranked[1].entry.id.0, 2);
        assert_eq!(ranked[1].place, Some(1)); // tie shares place
        assert_eq!(ranked[2].entry.id.0, 0);
        assert_eq!(ranked[2].place, Some(3));
        // DQ before DNS, both without a place.
        assert!(matches!(
            ranked[3].result.map(|r| &r.status),
            Some(ResultStatus::Disqualified(_))
        ));
        assert!(matches!(
            ranked[4].result.map(|r| &r.status),
            Some(ResultStatus::Dns)
        ));
        assert_eq!(ranked[3].place, None);
        assert_eq!(ranked[4].place, None);
    }

    #[test]
    fn entries_without_result_rank_last() {
        let meet = meet_with_results(vec![
            (Some(70_000), ResultStatus::Official),
            (None, ResultStatus::Official),
        ]);
        // second entry has Official status but no time -> not a finisher
        let ranked = rank_event(&meet, 0);
        assert_eq!(ranked[0].entry.id.0, 0);
        assert_eq!(ranked[0].place, Some(1));
        assert_eq!(ranked[1].place, None);
    }
}
