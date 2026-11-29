use anyhow::Result;
use meet_core::model::{
    Athlete, AthleteId, Club, ClubId, Course, Entry, EntryId, Event, EventId, Gender, Meet,
    ResultRecord, ResultStatus, Session, Stroke, SwimTime,
};

fn main() -> Result<()> {
    let mut meet = build_sample_meet();

    println!("Meet: {}", meet.name);
    println!("Clubs: {}", meet.clubs.len());
    println!("Athletes: {}", meet.athletes.len());
    println!("Sessions: {}", meet.sessions.len());
    println!("Entries: {}", meet.entries.len());
    println!("Results: {}", meet.results.len());

    // Quick sanity check on indexing into arenas by typed ID
    if let Some(first_entry) = meet.entries.first() {
        let athlete = &meet.athletes[first_entry.athlete_id.0 as usize];
        let club = &meet.clubs[athlete.club_id.0 as usize];
        println!(
            "First entry: {} {} ({}) -> seed {:?}",
            athlete.first_name, athlete.last_name, club.code, first_entry.seed_time
        );
    }

    // If your model types derive `Debug`, you can also dump the full structure:
    // println!("{meet:#?}");

    Ok(())
}

fn build_sample_meet() -> Meet {
    let club_id = ClubId(0);
    let athlete_id = AthleteId(0);
    let event_id = EventId(0);
    let entry_id = EntryId(0);

    let club = Club {
        id: club_id,
        code: "BER".to_string(),
        name: "Berliner Schwimmteam".to_string(),
        nation: *b"GER",
    };

    let athlete = Athlete {
        id: athlete_id,
        club_id,
        first_name: "Lukas".to_string(),
        last_name: "Weber".to_string(),
        birth_year: 2008,
        gender: Gender::Male,
    };

    let event = Event {
        id: event_id,
        number: 1,
        distance_m: 100,
        stroke: Stroke::Freestyle,
        gender: Gender::Male,
        heats: vec![],
    };

    let session = Session {
        number: 1,
        date: chrono::NaiveDate::from_ymd_opt(2026, 11, 14).expect("valid date"),
        events: vec![event],
    };

    let entry = Entry {
        id: entry_id,
        event_id,
        athlete_id,
        seed_time: SwimTime { millis: 54_320 }, // 54.32s
        heat_lane: Some((1, 4)),
    };

    let result = ResultRecord {
        entry_id,
        status: ResultStatus::Official,
        final_time: Some(SwimTime { millis: 53_890 }), // 53.89s
        splits: vec![],
    };

    Meet {
        name: "Herbst-Pokal Berlin".to_string(),
        course: Course::Short25m,
        clubs: vec![club],
        athletes: vec![athlete],
        sessions: vec![session],
        entries: vec![entry],
        results: vec![result],
    }
}
