//! Domain model of a swim meet. Codecs parse exchange formats (DSV8, LENEX,
//! SDIF) into these types.
//!
//! All text is stored as `Cow<'a, str>`: parsers fill in `Cow::Borrowed`
//! slices of the input buffer (zero-copy, zero-allocation), and consumers
//! that need to outlive the input can call `into_owned()`.

use std::borrow::Cow;

use chrono::{NaiveDate, NaiveTime};

/// Opaque ids. Parsers assign them sequentially from per-type arenas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EventId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EntryId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AthleteId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClubId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CoachId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OfficialId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RelayId(pub u32);

#[derive(Debug, Clone)]
pub struct Meet<'a> {
    pub name: Cow<'a, str>,
    pub location: Cow<'a, str>,
    pub course: Course,
    pub timing: Timing,
    pub organizer: Cow<'a, str>,
    pub host: Cow<'a, str>,
    pub venue: Option<Contact<'a>>,
    pub contact: Option<Contact<'a>>,
    pub entry_deadline: Option<(NaiveDate, NaiveTime)>,
    pub notes: Option<Cow<'a, str>>,
    pub fees: Vec<Fee<'a>>,
    pub ratings: Vec<Rating<'a>>,
    pub required_times: Vec<RequiredTime<'a>>,
    pub clubs: Vec<Club<'a>>,
    pub athletes: Vec<Athlete<'a>>,
    pub coaches: Vec<Coach<'a>>,
    pub officials: Vec<Official<'a>>,
    pub relays: Vec<Relay<'a>>,
    pub judges: Vec<JudgeAssignment<'a>>,
    pub sessions: Vec<Session>,
    pub entries: Vec<Entry>,
    pub results: Vec<ResultRecord<'a>>,
}

#[derive(Debug, Clone)]
pub struct Session {
    pub number: u16,
    pub date: NaiveDate,
    pub start_time: Option<NaiveTime>,
    pub events: Vec<Event>,
}

#[derive(Debug, Clone)]
pub struct Club<'a> {
    pub id: ClubId,
    pub code: Cow<'a, str>,
    pub name: Cow<'a, str>,
    pub nation: [u8; 3],
    /// Landesschwimmverband code as text ("0".."18", "99" for selection teams).
    pub parent: Cow<'a, str>,
    /// Raw `Lastschrift` flag ("J"/"N") if the record carried one.
    pub billing: Option<Cow<'a, str>>,
}

#[derive(Debug, Clone)]
pub struct Athlete<'a> {
    pub id: AthleteId,
    pub club_id: ClubId,
    /// DSV-ID (6-digit); 0 when unknown.
    pub dsv_id: u32,
    /// Veranstaltungs-ID: unique key of the athlete within this meet.
    pub start_no: u32,
    pub first_name: Cow<'a, str>,
    pub last_name: Cow<'a, str>,
    pub birth_year: u16,
    /// Altersklasse (JGAK), e.g. "A", "20", "80+"; None for plain year-age.
    pub age_class: Option<Cow<'a, str>>,
    pub gender: Gender,
    /// Up to three WA nation codes (3 ASCII bytes each), inline — storing
    /// them in a fixed array avoids one heap allocation per athlete.
    pub nationalities: [Option<[u8; 3]>; 3],
    pub coach_id: Option<CoachId>,
}

/// Wettkampfart: V/Z/F/E in entry lists, plus A/N in result lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventKind {
    Heat,
    Semifinal,
    Final,
    Decision,
    SwimOff,
    ReSwim,
}

/// Ausübung: GL/BE/AR/ST/WE/GB/KB/KR/X.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Exercise {
    Whole,
    Legs,
    Arms,
    Start,
    Turn,
    Glide,
    KicksBelly,
    KicksBack,
    Special,
}

#[derive(Debug, Clone)]
pub struct Event {
    pub id: EventId,
    pub number: u16,
    pub kind: EventKind,
    pub distance_m: u16,
    pub stroke: Stroke,
    pub exercise: Exercise,
    /// Anzahl Starter: 1 for individual, team size for relays.
    pub starters: u16,
    pub gender: Gender,
    pub heats: Vec<Heat>,
}

/// What an entry is for: an individual athlete or a relay team.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntrySubject {
    Athlete(AthleteId),
    Relay(RelayId),
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub id: EntryId,
    pub event_id: EventId,
    pub subject: EntrySubject,
    /// Meldezeit; 0 means "no seed time" (DSV sentinel 00:00:00,00).
    pub seed_time: SwimTime,
    pub heat_lane: Option<(u16, u8)>,
}

#[derive(Debug, Clone)]
pub struct Heat {
    pub number: u16,
    pub lanes: Vec<Option<EntryId>>,
}

#[derive(Debug, Clone)]
pub struct ResultRecord<'a> {
    pub entry_id: EntryId,
    /// `WertungsID`; 0 when the result is not tied to a rating.
    pub rating_id: u32,
    pub place: u32,
    pub status: ResultStatus<'a>,
    pub final_time: Option<SwimTime>,
    /// Reaction time in milliseconds, signed (+ after / - before the signal).
    pub reaction: Option<i32>,
    pub splits: Vec<Split>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResultStatus<'a> {
    Official,
    Disqualified(DqCode<'a>),
    Dns,
    Dnf,
}

#[derive(Debug, Clone)]
pub struct Coach<'a> {
    pub coach_id: CoachId,
    pub external_no: u32,
    pub first_name: Cow<'a, str>,
    pub last_name: Cow<'a, str>,
    pub gender: Option<Gender>,
}

/// One KARIABSCHNITT line: which session an official is assigned to.
#[derive(Debug, Clone)]
pub struct OfficialAssignment<'a> {
    pub session: u16,
    pub wish: Option<Cow<'a, str>>,
}

#[derive(Debug, Clone)]
pub struct Official<'a> {
    pub official_id: OfficialId,
    pub external_no: u32,
    pub first_name: Cow<'a, str>,
    pub last_name: Cow<'a, str>,
    pub gender: Option<Gender>,
    /// Kampfrichtergruppe: WKR/AUS/SCH/SPR.
    pub group: Cow<'a, str>,
    pub assignments: Vec<OfficialAssignment<'a>>,
}

/// One STAFFELPERSON line: a relay member for one event.
#[derive(Debug, Clone)]
pub struct RelayMember {
    pub event_id: EventId,
    pub athlete_id: Option<AthleteId>,
    pub position: u32,
}

#[derive(Debug, Clone)]
pub struct Relay<'a> {
    pub id: RelayId,
    pub team_number: u32,
    /// Veranstaltungs-ID of the relay within this meet.
    pub external_id: u32,
    pub name: Option<Cow<'a, str>>,
    /// Wertungsklasse: "JG" or "AK".
    pub rating_class: Cow<'a, str>,
    pub min_age: Cow<'a, str>,
    pub max_age: Option<Cow<'a, str>>,
    pub members: Vec<RelayMember>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwimTime {
    pub millis: u32,
}

/// Pool course from the VERANSTALTUNG Bahnlänge attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Course {
    Short25m,
    M50,
    /// Any other numeric length (16, 20, 33, ...); 0 for the "X" marker.
    Other(u16),
    /// FW — Freiwasser (open water).
    OpenWater,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timing {
    MANUAL,
    AUTOMATIC,
    SEMIAUTOMATIC,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Gender {
    Female,
    Male,
    /// D = divers.
    Other,
    /// X = gemischte Wettkämpfe (mixed).
    Mixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Split {
    pub distance_m: u16,
    pub cumulative_time: SwimTime,
    pub split_time: SwimTime,
    /// Relay leg (Startnummer within the relay); 0 for individual entries.
    pub leg: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stroke {
    Back,
    Breast,
    Fly,
    Freestyle,
    IM,
    Special,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DqCode<'a>(pub Cow<'a, str>);

/// A named person with optional address details (ANSPRECHPARTNER, AUSRICHTER,
/// MELDEADRESSE, VERANSTALTUNGSORT records).
#[derive(Debug, Clone)]
pub struct Contact<'a> {
    pub name: Cow<'a, str>,
    pub street: Option<Cow<'a, str>>,
    pub zip: Option<Cow<'a, str>>,
    pub city: Option<Cow<'a, str>>,
    pub country: Option<Cow<'a, str>>,
    pub phone: Option<Cow<'a, str>>,
    pub fax: Option<Cow<'a, str>>,
    pub email: Option<Cow<'a, str>>,
}

/// One MELDEGELD record.
#[derive(Debug, Clone)]
pub struct Fee<'a> {
    /// Meldegeld type keyword, uppercased (MELDEGELDPAUSCHALE, WKMELDEGELD, ...).
    pub kind: Cow<'a, str>,
    pub amount_cents: u32,
    pub event_number: Option<u16>,
}

/// One WERTUNG record: a rating (Wertung) attached to an event.
#[derive(Debug, Clone)]
pub struct Rating<'a> {
    pub id: u32,
    pub event_number: u16,
    pub event_kind: EventKind,
    /// Wertungsklasse: "JG" (Jahrgang) or "AK" (Altersklasse).
    pub class_type: Cow<'a, str>,
    pub min: Cow<'a, str>,
    pub max: Option<Cow<'a, str>>,
    pub gender: Option<Gender>,
    pub name: Cow<'a, str>,
}

/// One PFLICHTZEIT record: a required qualification time for a rating.
#[derive(Debug, Clone)]
pub struct RequiredTime<'a> {
    pub event_number: u16,
    pub event_kind: EventKind,
    pub class_type: Cow<'a, str>,
    pub min: Cow<'a, str>,
    pub max: Option<Cow<'a, str>>,
    pub time: SwimTime,
    pub gender: Option<Gender>,
}

/// One KAMPFGERICHT record: a judge assigned to a session in a result list.
#[derive(Debug, Clone)]
pub struct JudgeAssignment<'a> {
    pub session: u16,
    pub position: Cow<'a, str>,
    pub name: Cow<'a, str>,
    pub club: Cow<'a, str>,
}
