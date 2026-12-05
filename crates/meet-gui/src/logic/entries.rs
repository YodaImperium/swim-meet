//! Entry operations on the model. `EntryId`s are arena indices into
//! `meet.entries`, so removing an entry requires remapping every id that
//! points past it (heats' lane slots, results).

use meet_core::model::Meet;

/// Scratch (withdraw) an entry: removes its results, frees its lane slot,
/// removes the entry, and shifts all later `EntryId`s down by one so the
/// id == arena index invariant holds. Returns false if the id is unknown.
pub fn scratch_entry(meet: &mut Meet, entry_id: u32) -> bool {
    let Some(ix) = meet.entries.iter().position(|e| e.id.0 == entry_id) else {
        return false;
    };
    // Drop results of the scratched entry.
    meet.results.retain(|r| r.entry_id.0 != entry_id);
    // Free its lane slot.
    for session in &mut meet.sessions {
        for event in &mut session.events {
            for heat in &mut event.heats {
                for lane in &mut heat.lanes {
                    if lane.is_some_and(|l| l.0 == entry_id) {
                        *lane = None;
                    }
                }
            }
        }
    }
    meet.entries.remove(ix);
    // Remap ids of everything after the removed index.
    let shift = |id: &mut u32| {
        if *id > entry_id {
            *id -= 1;
        }
    };
    for entry in &mut meet.entries {
        shift(&mut entry.id.0);
    }
    for session in &mut meet.sessions {
        for event in &mut session.events {
            for heat in &mut event.heats {
                for l in heat.lanes.iter_mut().flatten() {
                    shift(&mut l.0);
                }
            }
        }
    }
    for result in &mut meet.results {
        shift(&mut result.entry_id.0);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::seeding::seed_event;
    use crate::logic::testutil::meet_with_seeds;
    use meet_core::model::{ResultRecord, ResultStatus, SwimTime};

    #[test]
    fn scratch_removes_entry_and_remaps_ids() {
        let mut meet = meet_with_seeds(&[60_000, 61_000, 62_000, 63_000]);
        seed_event(&mut meet, 0, 2); // 2 heats of 2 lanes
        meet.results.push(ResultRecord {
            entry_id: meet.entries[2].id,
            status: ResultStatus::Official,
            final_time: Some(SwimTime { millis: 61_500 }),
            splits: vec![],
        });
        // Scratch entry 1 (61_000).
        assert!(scratch_entry(&mut meet, 1));
        assert_eq!(meet.entries.len(), 3);
        // id == index invariant holds.
        assert!(
            meet.entries
                .iter()
                .enumerate()
                .all(|(i, e)| e.id.0 as usize == i)
        );
        // The result belonged to old entry 2 — it survives, remapped to id 1.
        assert_eq!(meet.results.len(), 1);
        assert_eq!(meet.results[0].entry_id.0, 1);
        assert_eq!(meet.results[0].final_time.map(|t| t.millis), Some(61_500));
        // Lanes: heats[0] held old ids [2, 3] -> remapped [1, 2];
        // heats[1] held [0, 1] -> the scratched one's slot is now empty.
        let event = &meet.sessions[0].events[0];
        let all_lanes: Vec<u32> = event
            .heats
            .iter()
            .flat_map(|h| h.lanes.iter().flatten().map(|l| l.0))
            .collect();
        assert_eq!(all_lanes, vec![1, 2, 0]);
        // Entry that was id 3 is now id 2 and still seeded.
        assert_eq!(meet.entries[2].seed_time.millis, 63_000);
    }

    #[test]
    fn scratch_unknown_id_is_noop() {
        let mut meet = meet_with_seeds(&[60_000]);
        assert!(!scratch_entry(&mut meet, 99));
        assert_eq!(meet.entries.len(), 1);
    }
}
