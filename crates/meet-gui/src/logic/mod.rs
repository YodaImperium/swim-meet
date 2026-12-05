//! Pure, headless-testable logic on top of meet-core's model: seeding,
//! ranking, report text generation, and display formatting. No gpui here.

pub mod entries;
pub mod ranking;
pub mod reports;
pub mod results;
pub mod seeding;
pub mod times;

use meet_core::model::{Course, Gender, Stroke, SwimTime};

/// `SwimTime` as `m:ss,cc` (or `h:mm:ss,cc`), DSV style with decimal comma.
pub fn format_time(t: SwimTime) -> String {
    let millis = t.millis;
    let hours = millis / 3_600_000;
    let mins = (millis % 3_600_000) / 60_000;
    let secs = (millis % 60_000) / 1_000;
    let centis = (millis % 1_000) / 10;
    if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02},{centis:02}")
    } else {
        format!("{mins}:{secs:02},{centis:02}")
    }
}

pub fn gender_str(g: &Gender) -> &'static str {
    match g {
        Gender::Female => "W",
        Gender::Male => "M",
        Gender::Other => "X",
    }
}

pub fn stroke_str(s: &Stroke) -> &'static str {
    match s {
        Stroke::Back => "Back",
        Stroke::Breast => "Breast",
        Stroke::Fly => "Fly",
        Stroke::Freestyle => "Freestyle",
        Stroke::IM => "IM",
        Stroke::Special => "Special",
    }
}

pub fn course_str(c: &Course) -> &'static str {
    match c {
        Course::Short25m => "25 m",
        Course::M50 => "50 m",
    }
}

/// Builders for small synthetic meets, shared by the logic unit tests.
#[cfg(test)]
#[allow(clippy::cast_possible_truncation)]
pub(crate) mod testutil {
    use meet_core::model::{
        Athlete, AthleteId, Club, ClubId, Course, Entry, EntryId, Event, EventId, Gender, Meet,
        ResultRecord, ResultStatus, Session, Stroke, SwimTime,
    };

    pub fn base_meet(n_entries: usize) -> Meet {
        let club = Club {
            id: ClubId(0),
            code: "TEST".into(),
            name: "Test Club".into(),
            nation: *b"GER",
            parent: String::new(),
            billing: None,
        };
        let athletes = (0..n_entries)
            .map(|i| Athlete {
                id: AthleteId(i as u32),
                club_id: ClubId(0),
                start_no: i as u32 + 1,
                first_name: format!("F{i}"),
                last_name: format!("L{i}"),
                birth_year: 2000,
                gender: Gender::Male,
            })
            .collect();
        let entries = (0..n_entries)
            .map(|i| Entry {
                id: EntryId(i as u32),
                event_id: EventId(0),
                athlete_id: AthleteId(i as u32),
                seed_time: SwimTime { millis: 0 },
                heat_lane: None,
            })
            .collect();
        Meet {
            name: "Test Meet".into(),
            course: Course::Short25m,
            clubs: vec![club],
            athletes,
            sessions: vec![Session {
                number: 1,
                date: chrono::NaiveDate::from_ymd_opt(2025, 1, 4).unwrap(),
                events: vec![Event {
                    id: EventId(0),
                    number: 1,
                    distance_m: 100,
                    stroke: Stroke::Freestyle,
                    gender: Gender::Male,
                    heats: Vec::new(),
                }],
            }],
            entries,
            results: Vec::new(),
        }
    }

    /// A meet with one event and one entry per seed time (millis).
    pub fn meet_with_seeds(seeds_millis: &[u32]) -> Meet {
        let mut meet = base_meet(seeds_millis.len());
        for (i, &m) in seeds_millis.iter().enumerate() {
            meet.entries[i].seed_time = SwimTime { millis: m };
        }
        meet
    }

    /// A meet with one event, one entry per spec, each with a result of the
    /// given final time / status.
    pub fn meet_with_results(specs: Vec<(Option<u32>, ResultStatus)>) -> Meet {
        let mut meet = base_meet(specs.len());
        for (i, (time, status)) in specs.into_iter().enumerate() {
            meet.entries[i].seed_time = SwimTime {
                millis: time.unwrap_or(0),
            };
            meet.results.push(ResultRecord {
                entry_id: EntryId(i as u32),
                status,
                final_time: time.map(|m| SwimTime { millis: m }),
                splits: Vec::new(),
            });
        }
        meet
    }
}
