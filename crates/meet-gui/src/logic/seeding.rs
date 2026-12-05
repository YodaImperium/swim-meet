//! Heat seeding and lane assignment: pure logic over meet-core's model.
//!
//! Convention: entries are sorted by seed time (fastest first); the fastest
//! `lane_count` entries form the last heat, the slowest the first. Entries
//! without a seed time (`0`) count as slowest. Within a heat the fastest
//! swimmer gets the center lane, then lanes alternate outward
//! (8 lanes: 4, 5, 3, 6, 2, 7, 1, 8).

use meet_core::model::{EntryId, Heat, Meet};

/// 1-based lane order for `lanes` lanes, fastest entry first.
#[allow(clippy::cast_possible_truncation)] // lanes are small (settings cap at 10)
pub fn lane_order(lanes: usize) -> Vec<u8> {
    let lanes = lanes.max(1);
    let center = lanes.div_ceil(2);
    let mut order = Vec::with_capacity(lanes);
    order.push(center as u8);
    for k in 1..lanes {
        if k <= lanes - center {
            order.push((center + k) as u8);
        }
        if center > k {
            order.push((center - k) as u8);
        }
    }
    order
}

fn find_event(meet: &Meet, event_id: u32) -> Option<(usize, usize)> {
    meet.sessions
        .iter()
        .enumerate()
        .flat_map(|(si, s)| s.events.iter().enumerate().map(move |(ei, e)| (si, ei, e)))
        .find(|(_, _, e)| e.id.0 == event_id)
        .map(|(si, ei, _)| (si, ei))
}

/// (Re-)generate the heats of `event_id`: sorts its entries by seed time,
/// chunks them into heats of `lane_count`, and assigns lanes center-out.
/// Writes `event.heats` and each entry's `heat_lane`. Returns the heat count.
#[allow(clippy::cast_possible_truncation)] // arena indices fit u32 for any real meet
pub fn seed_event(meet: &mut Meet, event_id: u32, lane_count: usize) -> usize {
    let Some((si, ei)) = find_event(meet, event_id) else {
        return 0;
    };
    let lanes = lane_count.max(1);

    // Entry indices of this event, fastest first (no seed = slowest).
    let mut idxs: Vec<usize> = meet
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.event_id.0 == event_id)
        .map(|(i, _)| i)
        .collect();
    idxs.sort_by_key(|&i| {
        let m = meet.entries[i].seed_time.millis;
        if m == 0 { u32::MAX } else { m }
    });

    let n = idxs.len();
    if n == 0 {
        meet.sessions[si].events[ei].heats.clear();
        return 0;
    }
    let heat_count = n.div_ceil(lanes);
    let lane_order = lane_order(lanes);

    let mut heats: Vec<Heat> = (1..=heat_count)
        .map(|h| Heat {
            number: h as u16,
            lanes: vec![None; lanes],
        })
        .collect();

    for (k, &entry_ix) in idxs.iter().enumerate() {
        // Fastest entries land in the last heat.
        let heat_ix = heat_count - 1 - k / lanes;
        let lane = lane_order[k % lanes]; // 1-based
        heats[heat_ix].lanes[(lane - 1) as usize] = Some(EntryId(entry_ix as u32));
        meet.entries[entry_ix].heat_lane = Some((heat_ix as u16 + 1, lane));
    }

    meet.sessions[si].events[ei].heats = heats;
    heat_count
}

/// Remove all heats of `event_id` and clear its entries' `heat_lane`.
pub fn clear_heats(meet: &mut Meet, event_id: u32) {
    if let Some((si, ei)) = find_event(meet, event_id) {
        meet.sessions[si].events[ei].heats.clear();
    }
    for e in &mut meet.entries {
        if e.event_id.0 == event_id {
            e.heat_lane = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::testutil::meet_with_seeds;

    #[test]
    fn lane_order_eight_lanes() {
        assert_eq!(lane_order(8), vec![4, 5, 3, 6, 2, 7, 1, 8]);
        assert_eq!(lane_order(5), vec![3, 4, 2, 5, 1]);
        assert_eq!(lane_order(1), vec![1]);
    }

    #[test]
    fn seeds_into_heats_fastest_last_center_lane() {
        // 10 entries, 8 lanes -> 2 heats; entry with the smallest time wins.
        let seeds: Vec<u32> = (0..10).map(|i| 60_000 + i * 1_000).collect();
        let mut meet = meet_with_seeds(&seeds);
        let heats = seed_event(&mut meet, 0, 8);
        assert_eq!(heats, 2);

        let event = &meet.sessions[0].events[0];
        assert_eq!(event.heats.len(), 2);
        assert_eq!(event.heats[0].lanes.len(), 8);

        // Fastest entry (seed 60_000, index 0) is in heat 2, lane 4 (center).
        assert_eq!(event.heats[1].lanes[3].map(|e| e.0), Some(0));
        assert_eq!(meet.entries[0].heat_lane, Some((2, 4)));
        // Heat 1 holds the two slowest entries (indices 8, 9): faster of the two
        // (8) gets the center lane 4, the slowest (9) lane 5.
        assert_eq!(event.heats[0].lanes[3].map(|e| e.0), Some(8));
        assert_eq!(event.heats[0].lanes[4].map(|e| e.0), Some(9));
        assert_eq!(meet.entries[9].heat_lane, Some((1, 5)));
        // Heat 2 is full: all 8 lanes assigned.
        assert!(event.heats[1].lanes.iter().all(Option::is_some));
    }

    #[test]
    fn unseeded_entries_go_first_heat_outer_lanes() {
        let mut meet = meet_with_seeds(&[0, 0, 55_000, 54_000]);
        let heats = seed_event(&mut meet, 0, 4);
        assert_eq!(heats, 1);
        let event = &meet.sessions[0].events[0];
        // lane order for 4 lanes is [2,3,1,4]; fastest (54_000, index 3) -> lane 2.
        assert_eq!(event.heats[0].lanes[1].map(|e| e.0), Some(3)); // lane 2
        assert_eq!(event.heats[0].lanes[2].map(|e| e.0), Some(2)); // lane 3
        // Unseeded (indices 0,1, stable order) -> outer lanes 1 and 4.
        assert_eq!(event.heats[0].lanes[0].map(|e| e.0), Some(0)); // lane 1
        assert_eq!(event.heats[0].lanes[3].map(|e| e.0), Some(1)); // lane 4
    }

    #[test]
    fn clear_heats_resets_lanes() {
        let mut meet = meet_with_seeds(&[60_000, 61_000]);
        seed_event(&mut meet, 0, 2);
        assert!(!meet.sessions[0].events[0].heats.is_empty());
        clear_heats(&mut meet, 0);
        assert!(meet.sessions[0].events[0].heats.is_empty());
        assert!(meet.entries.iter().all(|e| e.heat_lane.is_none()));
    }
}
