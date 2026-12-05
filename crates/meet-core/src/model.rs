#[derive(Debug, Clone, Copy)]
pub struct EventId(pub u32);

#[derive(Debug, Clone, Copy)]
pub struct EntryId(pub u32);

#[derive(Debug, Clone, Copy)]
pub struct AthleteId(pub u32);

#[derive(Debug, Clone, Copy)]
pub struct ClubId(pub u32);

#[derive(Debug, Clone, Copy)]
pub struct CoachId(pub u32);

#[derive(Debug, Clone, Copy)]
pub struct OfficialId(pub u32);

#[derive(Debug, Clone, Copy)]
pub struct RelayId(pub u32);

pub struct Meet {
    pub name: String,
    pub location: String,
    pub course: Course,
    pub timing: Timing,
    pub clubs: Vec<Club>,
    pub athletes: Vec<Athlete>,
    pub sessions: Vec<Session>,
    pub entries: Vec<Entry>,
    pub results: Vec<ResultRecord>,
}

pub struct Session {
    pub number: u16,
    pub date: chrono::NaiveDate,
    pub events: Vec<Event>,
}

pub struct Club {
    pub id: ClubId,
    pub code: String,
    pub name: String,
    pub nation: [u8; 3],
    pub parent: String,
    pub billing: Option<String>,
}

pub struct Athlete {
    pub id: AthleteId,
    pub club_id: ClubId,
    pub start_no: u32,
    pub first_name: String,
    pub last_name: String,
    pub birth_year: u16,
    pub gender: Gender,
}

pub struct Event {
    pub id: EventId,
    pub number: u16,
    pub distance_m: u16,
    pub stroke: Stroke,
    pub gender: Gender,
    pub heats: Vec<Heat>,
}

pub struct Entry {
    pub id: EntryId,
    pub event_id: EventId,
    pub athlete_id: AthleteId,
    pub seed_time: SwimTime,
    pub heat_lane: Option<(u16, u8)>,
}

pub struct Heat {
    pub number: u16,
    pub lanes: Vec<Option<EntryId>>,
}

pub struct ResultRecord {
    pub entry_id: EntryId,
    pub status: ResultStatus,
    pub final_time: Option<SwimTime>,
    pub splits: Vec<Split>,
}

pub enum ResultStatus {
    Official,
    Disqualified(DqCode),
    Dns,
    Dnf,
}

pub struct Coach {
    pub coach_id: CoachId,
    pub external_no: u32,
    pub first_name: String,
    pub last_name: String,
    pub gender: Option<Gender>,
}

pub struct Official {
    pub official_id: OfficialId,
    pub external_no: u32,
    pub first_name: String,
    pub last_name: String,
    pub gender: Option<Gender>,
}

pub struct Relay {
    pub id: RelayId,
    pub team_number: u32,
    pub external_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwimTime {
    pub millis: u32,
}

pub enum Course {
    Short25m,
    M50,
}

pub enum Timing {
    MANUAL,
    AUTOMATIC,
    SEMIAUTOMATIC,
}

pub enum Gender {
    Female,
    Male,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Split {
    pub distance_m: u16,
    pub cumulative_time: SwimTime,
    pub split_time: SwimTime,
}

pub enum Stroke {
    Back,
    Breast,
    Fly,
    Freestyle,
    IM,
    Special,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DqCode(pub String);
