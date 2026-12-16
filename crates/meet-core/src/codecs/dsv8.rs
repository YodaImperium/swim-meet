//! DSV8 — the line-based exchange format of the Deutscher Schwimm-Verband
//! ("DSV Standard", format version 8; see `DSV_Standard_8_*.pdf` at the repo
//! root).
//!
//! Line structure: `RECORDTYPE:field;field;...` — the record type is the
//! keyword before the first `:` (e.g. `WETTKAMPF`, `VEREIN`, `PNERGEBNIS`),
//! the rest is a `;`-separated field list. Fields are positional: optional
//! attributes still occupy their slot (empty between `;`). Leading/trailing
//! whitespace inside a field is allowed and trimmed. Lines starting with
//! `(*` are comments; `DATEIENDE` (no colon) must be the last element.
//!
//! The parser never panics on arbitrary input and never allocates per field:
//! scanning runs on `&[u8]` slices of the decoded text (itself zero-copy for
//! valid UTF-8), and strings are materialized only when a record is stored
//! into the model arenas. All problems are reported as [`Diagnostic`]s.

#![allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]

mod handlers;
mod records;
mod results;
#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::collections::HashMap;

use chrono::{NaiveDate, NaiveTime};

use super::common::{self, Fields, FxBuildHasher, Lines};
use super::{Codec, ParseOptions, ParseReport};
use crate::codecs::common::{
    parse_amount_cents, parse_clock, parse_date, parse_u16, parse_u32, swim_time_to_millis,
};
use crate::diagnostics::{DiagnosticCollector, ParseError, Severity, Span};
use crate::model::{
    Athlete, AthleteId, Club, ClubId, Coach, CoachId, Contact, Course, Entry, EntryId,
    EntrySubject, Event, EventId, EventKind, Exercise, Fee, Gender, JudgeAssignment, Official,
    Rating, Relay, RelayId, RequiredTime, ResultRecord, ResultStatus, Session, Stroke, SwimTime,
    Timing, DqCode,
};

/// Lookup maps in the parser use the fast `FxHash` hasher (integer/tuple keys).
type FxMap<K, V> = HashMap<K, V, FxBuildHasher>;

/// A record handler: `(body, absolute offset of body start)`.
type Handler<'a> = fn(&mut Parser<'a>, &'a [u8], Fields<'a>, usize);

/// The list type named by the mandatory `FORMAT:<list type>;<version>;` record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ListType {
    /// WETTKAMPFDEFINITIONSLISTE
    Definition,
    /// VEREINSMELDELISTE
    Registration,
    /// VEREINSERGEBNISLISTE
    ClubResult,
    /// WETTKAMPFERGEBNISLISTE
    MeetResult,
}

impl ListType {
    fn from_bytes(raw: &[u8]) -> Option<Self> {
        let raw = raw.trim_ascii();
        if raw.eq_ignore_ascii_case(b"WETTKAMPFDEFINITIONSLISTE") {
            Some(Self::Definition)
        } else if raw.eq_ignore_ascii_case(b"VEREINSMELDELISTE") {
            Some(Self::Registration)
        } else if raw.eq_ignore_ascii_case(b"VEREINSERGEBNISLISTE") {
            Some(Self::ClubResult)
        } else if raw.eq_ignore_ascii_case(b"WETTKAMPFERGEBNISLISTE") {
            Some(Self::MeetResult)
        } else {
            None
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Definition => "Wettkampfdefinitionsliste",
            Self::Registration => "Vereinsmeldeliste",
            Self::ClubResult => "Vereinsergebnisliste",
            Self::MeetResult => "Wettkampfergebnisliste",
        }
    }
}

fn in_set(raw: &[u8], set: &[&[u8]]) -> bool {
    let raw = raw.trim_ascii();
    set.iter().any(|s| raw.eq_ignore_ascii_case(s))
}

// Record ids used by the per-list-type `ALLOWED` bitmask below. The order is
// fixed by the dispatch match in `Parser::dispatch`.
const R_FORMAT: u8 = 0;
const R_ERZEUGER: u8 = 1;
const R_VERANSTALTUNG: u8 = 2;
const R_ABSCHNITT: u8 = 3;
const R_WETTKAMPF: u8 = 4;
const R_VERANSTALTUNGSORT: u8 = 5;
const R_AUSSCHREIBUNGIMNETZ: u8 = 6;
const R_VERANSTALTER: u8 = 7;
const R_AUSRICHTER: u8 = 8;
const R_MELDEADRESSE: u8 = 9;
const R_MELDESCHLUSS: u8 = 10;
const R_BANKVERBINDUNG: u8 = 11;
const R_LASTSCHRIFT: u8 = 12;
const R_BESONDERES: u8 = 13;
const R_NACHWEIS: u8 = 14;
const R_WERTUNG: u8 = 15;
const R_PFLICHTZEIT: u8 = 16;
const R_MELDEGELD: u8 = 17;
const R_VEREIN: u8 = 18;
const R_ANSPRECHPARTNER: u8 = 19;
const R_KARIMELDUNG: u8 = 20;
const R_KARIABSCHNITT: u8 = 21;
const R_TRAINER: u8 = 22;
const R_PNMELDUNG: u8 = 23;
const R_PERSON: u8 = 24;
const R_HANDICAP: u8 = 25;
const R_STARTPN: u8 = 26;
const R_STAFFEL_DEF: u8 = 27; // STMELDUNG / STAFFEL
const R_STARTST: u8 = 28;
const R_STAFFELPERSON: u8 = 29;
const R_KAMPFGERICHT: u8 = 30;
const R_PERSONENERGEBNIS: u8 = 31;
const R_PNERGEBNIS: u8 = 32;
const R_STERGEBNIS: u8 = 33;
const R_STAFFELERGEBNIS: u8 = 34;
const R_PNZWISCHENZEIT: u8 = 35;
const R_STZWISCHENZEIT: u8 = 36;
const R_PNREAKTION: u8 = 37;
const R_STABLOESE: u8 = 38;

const fn bits<const N: usize>(ids: [u8; N]) -> u64 {
    let mut mask = 0u64;
    let mut i = 0;
    while i < N {
        mask |= 1u64 << ids[i];
        i += 1;
    }
    mask
}

const COMMON_BITS: u64 = bits([R_FORMAT, R_ERZEUGER, R_VERANSTALTUNG, R_ABSCHNITT, R_WETTKAMPF]);

/// Which record ids each list type allows (spec sections 5.1–5.4), indexed by
/// `ListType as usize` (Definition=0, Registration=1, ClubResult=2, MeetResult=3).
const ALLOWED: [u64; 4] = [
    COMMON_BITS
        | bits([
            R_VERANSTALTUNGSORT,
            R_AUSSCHREIBUNGIMNETZ,
            R_VERANSTALTER,
            R_AUSRICHTER,
            R_MELDEADRESSE,
            R_MELDESCHLUSS,
            R_BANKVERBINDUNG,
            R_LASTSCHRIFT,
            R_BESONDERES,
            R_NACHWEIS,
            R_WERTUNG,
            R_PFLICHTZEIT,
            R_MELDEGELD,
        ]),
    COMMON_BITS
        | bits([
            R_VEREIN,
            R_ANSPRECHPARTNER,
            R_KARIMELDUNG,
            R_KARIABSCHNITT,
            R_TRAINER,
            R_PNMELDUNG,
            R_HANDICAP,
            R_STARTPN,
            R_STAFFEL_DEF,
            R_STARTST,
            R_STAFFELPERSON,
        ]),
    COMMON_BITS
        | bits([
            R_VERANSTALTER,
            R_AUSRICHTER,
            R_KAMPFGERICHT,
            R_WERTUNG,
            R_VEREIN,
            R_PERSON,
            R_PERSONENERGEBNIS,
            R_STAFFEL_DEF,
            R_STAFFELPERSON,
            R_STAFFELERGEBNIS,
            R_PNZWISCHENZEIT,
            R_PNREAKTION,
            R_STZWISCHENZEIT,
            R_STABLOESE,
        ]),
    COMMON_BITS
        | bits([
            R_VERANSTALTER,
            R_AUSRICHTER,
            R_KAMPFGERICHT,
            R_WERTUNG,
            R_VEREIN,
            R_PNERGEBNIS,
            R_STERGEBNIS,
            R_STAFFELPERSON,
            R_PNZWISCHENZEIT,
            R_PNREAKTION,
            R_STZWISCHENZEIT,
            R_STABLOESE,
        ]),
];

fn parse_event_kind(raw: &[u8]) -> Option<EventKind> {
    match raw.trim_ascii() {
        b"V" => Some(EventKind::Heat),
        b"Z" => Some(EventKind::Semifinal),
        b"F" => Some(EventKind::Final),
        b"E" => Some(EventKind::Decision),
        b"A" => Some(EventKind::SwimOff),
        b"N" => Some(EventKind::ReSwim),
        _ => None,
    }
}

fn parse_gender(raw: &[u8]) -> Option<Gender> {
    match raw.trim_ascii() {
        b"M" => Some(Gender::Male),
        b"W" => Some(Gender::Female),
        b"D" => Some(Gender::Other),
        b"X" => Some(Gender::Mixed),
        _ => None,
    }
}

fn parse_stroke(raw: &[u8]) -> Option<Stroke> {
    match raw.trim_ascii() {
        b"F" => Some(Stroke::Freestyle),
        b"R" => Some(Stroke::Back),
        b"B" => Some(Stroke::Breast),
        b"S" => Some(Stroke::Fly),
        b"L" => Some(Stroke::IM),
        b"X" => Some(Stroke::Special),
        _ => None,
    }
}

fn parse_exercise(raw: &[u8]) -> Option<Exercise> {
    match raw.trim_ascii() {
        b"GL" => Some(Exercise::Whole),
        b"BE" => Some(Exercise::Legs),
        b"AR" => Some(Exercise::Arms),
        b"ST" => Some(Exercise::Start),
        b"WE" => Some(Exercise::Turn),
        b"GB" => Some(Exercise::Glide),
        b"KB" => Some(Exercise::KicksBelly),
        b"KR" => Some(Exercise::KicksBack),
        b"X" => Some(Exercise::Special),
        _ => None,
    }
}

fn parse_timing(raw: &[u8]) -> Option<Timing> {
    let raw = raw.trim_ascii();
    if raw.eq_ignore_ascii_case(b"AUTOMATISCH") {
        Some(Timing::AUTOMATIC)
    } else if raw.eq_ignore_ascii_case(b"HANDZEIT") {
        Some(Timing::MANUAL)
    } else if raw.eq_ignore_ascii_case(b"HALBAUTOMATISCH") {
        Some(Timing::SEMIAUTOMATIC)
    } else {
        None
    }
}

/// Bahnlänge attribute: 16/20/25/33/50, `FW` (Freiwasser) or `X` (other).
fn parse_course(raw: &[u8]) -> Option<Course> {
    let raw = raw.trim_ascii();
    if raw.eq_ignore_ascii_case(b"FW") {
        return Some(Course::OpenWater);
    }
    if raw.eq_ignore_ascii_case(b"X") {
        return Some(Course::Other(0));
    }
    match parse_u16(raw)? {
        25 => Some(Course::Short25m),
        50 => Some(Course::M50),
        n => Some(Course::Other(n)),
    }
}

/// J/N flag.
fn parse_jn(raw: &[u8]) -> Option<bool> {
    match raw.trim_ascii() {
        b"J" => Some(true),
        b"N" => Some(false),
        _ => None,
    }
}

/// JGAK value: 4-digit year or age class like `A`, `20`, `80+`.
fn parse_jgak(raw: &[u8]) -> Option<Cow<'_, str>> {
    let raw = raw.trim_ascii();
    if raw.is_empty() {
        None
    } else {
        Some(Cow::Borrowed(to_str(raw)))
    }
}

fn parse_swim_time(raw: &[u8]) -> Option<SwimTime> {
    swim_time_to_millis(raw).map(|millis| SwimTime { millis })
}

/// Borrow a field as `&str`. The whole input was validated as UTF-8 up front,
/// so this cannot fail; `unwrap_or("")` is panic-free insurance regardless.
fn to_str(raw: &[u8]) -> &str {
    std::str::from_utf8(raw.trim_ascii()).unwrap_or("")
}

/// Borrow a field as `Cow::Borrowed` text for the model arenas (zero-copy).
fn text(raw: &[u8]) -> Cow<'_, str> {
    Cow::Borrowed(to_str(raw))
}

/// DSV names are `Nachname, Vorname`; tolerate `Vorname Nachname`.
/// Returns `(first_name, last_name)`, both borrowed from the input.
fn split_name(raw: &[u8]) -> (Cow<'_, str>, Cow<'_, str>) {
    let s = to_str(raw);
    if let Some((last, first)) = s.split_once(',') {
        (Cow::Borrowed(first.trim()), Cow::Borrowed(last.trim()))
    } else if let Some((first, last)) = s.split_once(' ') {
        (Cow::Borrowed(first), Cow::Borrowed(last.trim()))
    } else {
        (Cow::Borrowed(s), Cow::Borrowed(""))
    }
}

/// First 3 bytes of a WA-Nationenkürzel.
fn wa3(src: &[u8]) -> [u8; 3] {
    let src = src.trim_ascii();
    let mut out = [0u8; 3];
    let len = src.len().min(3);
    out[..len].copy_from_slice(&src[..len]);
    out
}

/// Kampfrichter roles/positions (KARIABSICHT Einsatzwunsch, KAMPFGERICHT Position).
const ROLE_CODES: &[&[u8]] = &[
    b"SCH", b"STA", b"ZRO", b"ZR", b"ZNO", b"ZN", b"RZN", b"SR", b"WRO", b"WR", b"AUS", b"SP",
    b"PKF", b"STO", b"WKH", b"ASCH", b"SIB", b"SAUF", b"VER", b"ZBV",
];

fn parse_role(raw: &[u8]) -> Option<Cow<'_, str>> {
    let raw = raw.trim_ascii();
    if in_set(raw, ROLE_CODES) {
        Some(Cow::Borrowed(to_str(raw)))
    } else {
        None
    }
}

/// Erhöhtes nachträgliches Meldegeld: E/F/N.
fn parse_enm(raw: &[u8]) -> Option<Cow<'_, str>> {
    let raw = raw.trim_ascii();
    if in_set(raw, &[b"E", b"F", b"N"]) {
        Some(Cow::Borrowed(to_str(raw)))
    } else {
        None
    }
}

/// Reaction sign: `+` (after the signal) or `-` (before it).
fn parse_sign(raw: &[u8]) -> Option<i32> {
    match raw.trim_ascii() {
        b"+" => Some(1),
        b"-" | b"\xE2\x88\x92" => Some(-1), // ASCII or Unicode minus (UTF-8 bytes)
        _ => None,
    }
}

/// One pending intermediate time (PNZWISCHENZEIT / STZWISCHENZEIT).
struct PendingSplit {
    entry: EntryId,
    leg: u32,
    distance_m: u16,
    cumulative_millis: u32,
}

/// Input for [`Parser::upsert_athlete`].
struct AthleteInput<'a> {
    club_id: ClubId,
    dsv_id: u32,
    ext_id: u32,
    first_name: Cow<'a, str>,
    last_name: Cow<'a, str>,
    birth_year: u16,
    age_class: Option<Cow<'a, str>>,
    gender: Gender,
    nationalities: [Option<[u8; 3]>; 3],
    coach_id: Option<CoachId>,
}

/// The DSV8 codec.
pub struct Dsv8;

impl Codec for Dsv8 {
    fn name(&self) -> &'static str {
        "DSV8"
    }

    fn parse<'a>(
        &self,
        input: &'a [u8],
        options: &ParseOptions,
    ) -> Result<ParseReport<'a>, ParseError> {
        // The report borrows from `input`, so the input must be UTF-8 text.
        // Legacy encodings are decoded by the caller (see common::decode_input).
        let text: &'a str = match std::str::from_utf8(input) {
            Ok(t) => t.strip_prefix('\u{feff}').unwrap_or(t),
            Err(e) => {
                let mut diags = DiagnosticCollector::new(input, options.max_diagnostics);
                let pos = e.valid_up_to();
                diags.push(
                    Severity::Error,
                    Span::new(pos, (pos + 1).min(input.len())),
                    "DSV8_NOT_UTF8",
                    || "input is not valid UTF-8; decode legacy encodings with decode_input(.., SourceEncoding) first".to_string(),
                );
                return Err(ParseError {
                    diagnostics: diags.into_vec(),
                });
            }
        };
        let diags = DiagnosticCollector::new(text.as_bytes(), options.max_diagnostics);
        // Cheap pre-pass (one SIMD memchr per line, ~0.5 ms/8 MiB): size the
        // arenas and lookup maps once up front, so the parse itself never
        // grows or rehashes them. `entries` is the only arena that can reach
        // one record per line, so it gets the full count; results/splits and
        // entity arenas get a quarter (list-type dependent, bounded memory).
        let line_hint = memchr::memchr_iter(b'\n', text.as_bytes()).count() + 1;
        let entity_hint = line_hint / 4 + 8;
        let parser = Parser {
            lines: Lines::new(text.as_bytes()),
            input: text,
            strict: options.strict,
            diags,
            seen_format: false,
            seen_dateiende: false,
            list_type: None,
            format_version: None,
            name: Cow::Borrowed(""),
            location: Cow::Borrowed(""),
            course: None,
            timing: None,
            organizer: Cow::Borrowed(""),
            host: Cow::Borrowed(""),
            venue: None,
            contact: None,
            entry_deadline: None,
            notes: None,
            sessions: Vec::with_capacity(8),
            session_by_number: FxMap::with_capacity_and_hasher(8, FxBuildHasher::default()),
            events: Vec::with_capacity(entity_hint),
            event_session: Vec::with_capacity(entity_hint),
            event_by_key: FxMap::with_capacity_and_hasher(entity_hint, FxBuildHasher::default()),
            event_by_number: FxMap::with_capacity_and_hasher(entity_hint, FxBuildHasher::default()),
            clubs: Vec::with_capacity(entity_hint),
            club_by_kennzahl: FxMap::with_capacity_and_hasher(entity_hint, FxBuildHasher::default()),
            athletes: Vec::with_capacity(entity_hint),
            athlete_by_ext: FxMap::with_capacity_and_hasher(entity_hint, FxBuildHasher::default()),
            athlete_by_dsv: FxMap::with_capacity_and_hasher(entity_hint, FxBuildHasher::default()),
            coaches: Vec::with_capacity(entity_hint),
            coach_by_ext: FxMap::with_capacity_and_hasher(entity_hint, FxBuildHasher::default()),
            officials: Vec::with_capacity(entity_hint),
            official_by_ext: FxMap::with_capacity_and_hasher(entity_hint, FxBuildHasher::default()),
            relays: Vec::with_capacity(entity_hint),
            relay_by_ext: FxMap::with_capacity_and_hasher(entity_hint, FxBuildHasher::default()),
            entries: Vec::with_capacity(line_hint),
            entry_by_key: FxMap::with_capacity_and_hasher(line_hint, FxBuildHasher::default()),
            results: Vec::with_capacity(entity_hint),
            result_by_key: FxMap::with_capacity_and_hasher(entity_hint, FxBuildHasher::default()),
            pending_splits: Vec::with_capacity(entity_hint),
            pending_reactions: Vec::with_capacity(entity_hint),
            fees: Vec::with_capacity(entity_hint),
            ratings: Vec::with_capacity(entity_hint),
            required_times: Vec::with_capacity(entity_hint),
            judges: Vec::with_capacity(entity_hint),
        };
        parser.run()
    }
}

/// Scan state for one parse run: borrows the decoded input, owns the
/// diagnostics collector and the arenas under construction.
struct Parser<'a> {
    lines: Lines<'a>,
    input: &'a str,
    strict: bool,
    diags: DiagnosticCollector<'a>,
    seen_format: bool,
    seen_dateiende: bool,
    list_type: Option<ListType>,
    #[allow(dead_code)]
    format_version: Option<u32>,
    name: Cow<'a, str>,
    location: Cow<'a, str>,
    course: Option<Course>,
    timing: Option<Timing>,
    organizer: Cow<'a, str>,
    host: Cow<'a, str>,
    venue: Option<Contact<'a>>,
    contact: Option<Contact<'a>>,
    entry_deadline: Option<(NaiveDate, NaiveTime)>,
    notes: Option<Cow<'a, str>>,
    sessions: Vec<Session>,
    session_by_number: FxMap<u16, usize>,
    events: Vec<Event>,
    /// Parallel to `events`: the Abschnittsnr. each event belongs to.
    event_session: Vec<u16>,
    event_by_key: FxMap<(u16, EventKind), EventId>,
    event_by_number: FxMap<u16, EventId>,
    clubs: Vec<Club<'a>>,
    club_by_kennzahl: FxMap<u32, ClubId>,
    athletes: Vec<Athlete<'a>>,
    /// Veranstaltungs-ID -> athlete.
    athlete_by_ext: FxMap<u32, AthleteId>,
    /// DSV-ID -> athlete (only when `dsv_id` != 0).
    athlete_by_dsv: FxMap<u32, AthleteId>,
    coaches: Vec<Coach<'a>>,
    coach_by_ext: FxMap<u32, CoachId>,
    officials: Vec<Official<'a>>,
    official_by_ext: FxMap<u32, usize>,
    relays: Vec<Relay<'a>>,
    /// Veranstaltungs-ID der Staffel -> relay.
    relay_by_ext: FxMap<u32, RelayId>,
    entries: Vec<Entry>,
    entry_by_key: FxMap<(EntrySubject, EventId), EntryId>,
    results: Vec<ResultRecord<'a>>,
    /// (entry, `WertungsID`) -> index into `results`.
    result_by_key: FxMap<(EntryId, u32), usize>,
    pending_splits: Vec<PendingSplit>,
    /// entry -> reaction time in millis (signed).
    pending_reactions: Vec<(EntryId, i32)>,
    fees: Vec<Fee<'a>>,
    ratings: Vec<Rating<'a>>,
    required_times: Vec<RequiredTime<'a>>,
    judges: Vec<JudgeAssignment<'a>>,
}

impl<'a> Parser<'a> {
    fn run(mut self) -> Result<ParseReport<'a>, ParseError> {
        while let Some((offset, line)) = self.lines.next() {
            self.dispatch(offset, line);
            if self.strict && self.diags.has_errors() {
                return Err(ParseError {
                    diagnostics: self.diags.into_vec(),
                });
            }
        }
        self.finish()
    }

    // ----- field helpers ---------------------------------------------------

    fn span(base: usize, rel: usize, raw: &[u8]) -> Span {
        Span::new(base + rel, base + rel + raw.len())
    }

    /// Next field, mandatory and non-empty.
    fn require<'f>(
        &mut self,
        fields: &mut Fields<'f>,
        base: usize,
        end: usize,
        name: &'static str,
    ) -> Option<(usize, &'f [u8])> {
        match fields.next() {
            Some((rel, raw)) if !raw.trim_ascii().is_empty() => Some((rel, raw)),
            Some((rel, raw)) => {
                self.diags.push(
                    Severity::Error,
                    Self::span(base, rel, raw),
                    "DSV8_MISSING_FIELD",
                    || format!("required field {name} is empty"),
                );
                None
            }
            None => {
                self.diags.push(
                    Severity::Error,
                    Span::new(end, end),
                    "DSV8_MISSING_FIELD",
                    || format!("required field {name} is missing"),
                );
                None
            }
        }
    }

    /// Next field, mandatory, parsed with `parse`.
    fn require_value<'f, T>(
        &mut self,
        fields: &mut Fields<'f>,
        base: usize,
        end: usize,
        name: &'static str,
        parse: fn(&'f [u8]) -> Option<T>,
        what: &'static str,
    ) -> Option<(usize, &'f [u8], T)> {
        let (rel, raw) = self.require(fields, base, end, name)?;
        if let Some(v) = parse(raw) { Some((rel, raw, v)) } else {
            self.diags.push(
                Severity::Error,
                Self::span(base, rel, raw),
                "DSV8_INVALID_FIELD",
                || format!(
                    "{name} {:?} is not {what}",
                    String::from_utf8_lossy(raw.trim_ascii())
                ),
            );
            None
        }
    }

    /// Next field if present and non-empty (raw).
    #[allow(clippy::unused_self)]
    fn optional<'f>(
        &mut self,
        fields: &mut Fields<'f>,
        _name: &'static str,
    ) -> Option<(usize, &'f [u8])> {
        match fields.next() {
            Some((rel, raw)) if !raw.trim_ascii().is_empty() => Some((rel, raw)),
            _ => None,
        }
    }

    /// Next field if present and non-empty, parsed with `parse`.
    fn optional_value<'f, T>(
        &mut self,
        fields: &mut Fields<'f>,
        base: usize,
        name: &'static str,
        parse: fn(&'f [u8]) -> Option<T>,
        what: &'static str,
    ) -> Option<(usize, &'f [u8], T)> {
        let (rel, raw) = self.optional(fields, name)?;
        if let Some(v) = parse(raw) { Some((rel, raw, v)) } else {
            self.diags.push(
                Severity::Error,
                Self::span(base, rel, raw),
                "DSV8_INVALID_FIELD",
                || format!(
                    "{name} {:?} is not {what}",
                    String::from_utf8_lossy(raw.trim_ascii())
                ),
            );
            None
        }
    }

    fn require_u16<'f>(
        &mut self,
        fields: &mut Fields<'f>,
        base: usize,
        end: usize,
        name: &'static str,
    ) -> Option<(usize, &'f [u8], u16)> {
        self.require_value(fields, base, end, name, parse_u16, "a number")
    }

    fn require_u32<'f>(
        &mut self,
        fields: &mut Fields<'f>,
        base: usize,
        end: usize,
        name: &'static str,
    ) -> Option<(usize, &'f [u8], u32)> {
        self.require_value(fields, base, end, name, parse_u32, "a number")
    }

    /// Warn about any non-empty field beyond the record's defined attributes.
    fn expect_end(&mut self, fields: &mut Fields, base: usize, record: &'static str) {
        for (rel, extra) in fields {
            if !extra.trim_ascii().is_empty() {
                self.diags.push(
                    Severity::Warning,
                    Self::span(base, rel, extra),
                    "DSV8_EXTRA_FIELD",
                    || format!(
                        "{record}: unexpected extra field {:?}",
                        String::from_utf8_lossy(extra.trim_ascii())
                    ),
                );
            }
        }
    }

    /// Read the three optional Nationalität fields into an inline array.
    fn read_nationalities(&mut self, fields: &mut Fields) -> [Option<[u8; 3]>; 3] {
        let mut out = [None, None, None];
        for (slot, name) in out
            .iter_mut()
            .zip(["Nationalität 1", "Nationalität 2", "Nationalität 3"])
        {
            if let Some((_, raw)) = self.optional(fields, name) {
                *slot = Some(wa3(raw));
            }
        }
        out
    }

    /// Read an 8-field contact block (Name, Straße, PLZ, Ort, Land, Telefon,
    /// Fax, eMail). Name is mandatory; eMail only when `email_required`.
    fn read_contact(
        &mut self,
        fields: &mut Fields<'a>,
        base: usize,
        end: usize,
        email_required: bool,
    ) -> Option<Contact<'a>> {
        let (_, name) = self.require(fields, base, end, "Name")?;
        let street = self.optional(fields, "Straße").map(|(_, r)| text(r));
        let zip = self.optional(fields, "PLZ").map(|(_, r)| text(r));
        let city = self.optional(fields, "Ort").map(|(_, r)| text(r));
        let country = self.optional(fields, "Land").map(|(_, r)| text(r));
        let phone = self.optional(fields, "Telefon").map(|(_, r)| text(r));
        let fax = self.optional(fields, "Fax").map(|(_, r)| text(r));
        let email = if email_required {
            let (_, raw) = self.require(fields, base, end, "eMail")?;
            Some(text(raw))
        } else {
            self.optional(fields, "eMail").map(|(_, r)| text(r))
        };
        Some(Contact {
            name: text(name),
            street,
            zip,
            city,
            country,
            phone,
            fax,
            email,
        })
    }

    // ----- reference resolution --------------------------------------------

    fn event_by_number(&mut self, number: u16, span: Span) -> Option<EventId> {
        if let Some(&id) = self.event_by_number.get(&number) { Some(id) } else {
            self.diags.push(
                Severity::Error,
                span,
                "DSV8_UNKNOWN_REF",
                || format!("unknown Wettkampfnr. {number}"),
            );
            None
        }
    }

    fn event_by_key(&mut self, number: u16, kind: EventKind, span: Span) -> Option<EventId> {
        if let Some(&id) = self.event_by_key.get(&(number, kind)) { Some(id) } else {
            self.diags.push(
                Severity::Error,
                span,
                "DSV8_UNKNOWN_REF",
                || format!("unknown Wettkampf {number} ({kind:?})"),
            );
            None
        }
    }

    fn athlete_by_ext(&mut self, ext: u32, span: Span) -> Option<AthleteId> {
        if let Some(&id) = self.athlete_by_ext.get(&ext) { Some(id) } else {
            self.diags.push(
                Severity::Error,
                span,
                "DSV8_UNKNOWN_REF",
                || format!("unknown Veranstaltungs-ID des Schwimmers {ext}"),
            );
            None
        }
    }

    fn relay_by_ext(&mut self, ext: u32, span: Span) -> Option<RelayId> {
        if let Some(&id) = self.relay_by_ext.get(&ext) { Some(id) } else {
            self.diags.push(
                Severity::Error,
                span,
                "DSV8_UNKNOWN_REF",
                || format!("unknown Veranstaltungs-ID der Staffel {ext}"),
            );
            None
        }
    }

    fn upsert_club(
        &mut self,
        kennzahl: u32,
        code: Cow<'a, str>,
        name: Cow<'a, str>,
        nation: [u8; 3],
        parent: Cow<'a, str>,
        billing: Option<Cow<'a, str>>,
    ) -> ClubId {
        match self.club_by_kennzahl.entry(kennzahl) {
            std::collections::hash_map::Entry::Occupied(e) => *e.get(),
            std::collections::hash_map::Entry::Vacant(e) => {
                let id = ClubId(self.clubs.len() as u32);
                self.clubs.push(Club {
                    id,
                    code,
                    name,
                    nation,
                    parent,
                    billing,
                });
                e.insert(id);
                id
            }
        }
    }

    /// Insert a new athlete (or return the existing one for the same
    /// Veranstaltungs-ID).
    fn upsert_athlete(&mut self, input: AthleteInput<'a>) -> AthleteId {
        match self.athlete_by_ext.entry(input.ext_id) {
            std::collections::hash_map::Entry::Occupied(e) => *e.get(),
            std::collections::hash_map::Entry::Vacant(e) => {
                let id = AthleteId(self.athletes.len() as u32);
                self.athletes.push(Athlete {
                    id,
                    club_id: input.club_id,
                    dsv_id: input.dsv_id,
                    start_no: input.ext_id,
                    first_name: input.first_name,
                    last_name: input.last_name,
                    birth_year: input.birth_year,
                    age_class: input.age_class,
                    gender: input.gender,
                    nationalities: input.nationalities,
                    coach_id: input.coach_id,
                });
                e.insert(id);
                if input.dsv_id != 0 {
                    self.athlete_by_dsv.insert(input.dsv_id, id);
                }
                id
            }
        }
    }

    fn upsert_relay(
        &mut self,
        team_number: u32,
        ext_id: u32,
        rating_class: Cow<'a, str>,
        min_age: Cow<'a, str>,
        max_age: Option<Cow<'a, str>>,
        name: Option<Cow<'a, str>>,
    ) -> RelayId {
        match self.relay_by_ext.entry(ext_id) {
            std::collections::hash_map::Entry::Occupied(e) => *e.get(),
            std::collections::hash_map::Entry::Vacant(e) => {
                let id = RelayId(self.relays.len() as u32);
                self.relays.push(Relay {
                    id,
                    team_number,
                    external_id: ext_id,
                    name,
                    rating_class,
                    min_age,
                    max_age,
                    members: Vec::new(),
                });
                e.insert(id);
                id
            }
        }
    }

    /// Find or create the entry for (subject, event). Returns the id and
    /// whether the entry already existed — one map probe, not two.
    fn entry_for(
        &mut self,
        subject: EntrySubject,
        event_id: EventId,
        seed: SwimTime,
    ) -> (EntryId, bool) {
        let key = (subject, event_id);
        // `entry` hashes the key once; `get`+`insert` would hash it twice.
        match self.entry_by_key.entry(key) {
            std::collections::hash_map::Entry::Occupied(e) => (*e.get(), true),
            std::collections::hash_map::Entry::Vacant(e) => {
                let id = EntryId(self.entries.len() as u32);
                self.entries.push(Entry {
                    id,
                    event_id,
                    subject,
                    seed_time: seed,
                    heat_lane: None,
                });
                e.insert(id);
                (id, false)
            }
        }
    }

    fn push_result(
        &mut self,
        entry: EntryId,
        rating_id: u32,
        place: u32,
        status: ResultStatus<'a>,
        final_time: Option<SwimTime>,
        span: Span,
    ) {
        let rec = ResultRecord {
            entry_id: entry,
            rating_id,
            place,
            status,
            final_time,
            reaction: None,
            splits: Vec::new(),
        };
        let key = (entry, rating_id);
        match self.result_by_key.entry(key) {
            std::collections::hash_map::Entry::Occupied(e) => {
                self.diags.push(
                    Severity::Warning,
                    span,
                    "DSV8_DUPLICATE_RESULT",
                    || format!("duplicate result for entry {entry:?} rating {rating_id}; replacing"),
                );
                self.results[*e.get()] = rec;
            }
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(self.results.len());
                self.results.push(rec);
            }
        }
    }

    /// Map "Grund der Nichtwertung" to a status; `bemerkung` becomes the DQ code.
    fn status_from_grund(
        &mut self,
        grund: Option<&'a [u8]>,
        bemerkung: Option<&'a [u8]>,
        span: Span,
    ) -> ResultStatus<'a> {
        match grund.map(<[u8]>::trim_ascii) {
            None => ResultStatus::Official,
            Some(b"DS") => {
                ResultStatus::Disqualified(DqCode(bemerkung.map_or(Cow::Borrowed(""), text)))
            }
            Some(b"NA" | b"AB") => ResultStatus::Dns,
            Some(b"AU" | b"ZU") => ResultStatus::Dnf,
            Some(other) => {
                self.diags.push(
                    Severity::Warning,
                    span,
                    "DSV8_INVALID_FIELD",
                    || format!(
                        "unknown Grund der Nichtwertung {:?}; treating as official",
                        String::from_utf8_lossy(other)
                    ),
                );
                ResultStatus::Official
            }
        }
    }

    // ----- dispatch ----------------------------------------------------------

    #[allow(clippy::too_many_lines)]
    fn dispatch(&mut self, offset: usize, line: &'a [u8]) {
        let trimmed = line.trim_ascii();
        if trimmed.is_empty() || trimmed.starts_with(b"(*") {
            return; // blank line or (* comment *)
        }
        if self.seen_dateiende {
            self.diags.push(
                Severity::Warning,
                Span::new(offset, offset + line.len()),
                "DSV8_CONTENT_AFTER_DATEIENDE",
                || "record after DATEIENDE is ignored".to_string(),
            );
            return;
        }
        // One memchr2 pass over the line yields both the record type and
        // the field iterator.
        let Some((raw_rt, fields)) = common::Record::new(line).split() else {
            if trimmed.eq_ignore_ascii_case(b"DATEIENDE") {
                self.seen_dateiende = true;
            } else {
                self.diags.push(
                    Severity::Warning,
                    Span::new(offset, offset + line.len()),
                    "DSV8_MALFORMED_LINE",
                    || format!(
                        "line without record colon: {:?}",
                        String::from_utf8_lossy(trimmed)
                    ),
                );
            }
            return;
        };
        let rt = raw_rt.trim_ascii();
        if rt.eq_ignore_ascii_case(b"DATEIENDE") {
            self.seen_dateiende = true;
            return;
        }
        let colon = raw_rt.len();
        if !self.seen_format {
            if rt.eq_ignore_ascii_case(b"FORMAT") {
                self.seen_format = true;
            } else {
                self.diags.push(
                    Severity::Error,
                    Span::new(offset, offset + colon),
                    "DSV8_FORMAT_NOT_FIRST",
                    || "the first element of the file must be FORMAT".to_string(),
                );
            }
        }
        let base = offset;
        // Single pass over the known record-type constants: resolves the
        // handler and the record id (for the per-list ALLOWED bitmask).
        let (id, handler): (u8, Handler<'a>) = match rt {
            b"FORMAT" => (R_FORMAT, Self::handle_format),
            b"ERZEUGER" => (R_ERZEUGER, Self::handle_erzeuger),
            b"VERANSTALTUNG" => (R_VERANSTALTUNG, Self::handle_veranstaltung),
            b"ABSCHNITT" => (R_ABSCHNITT, Self::handle_abschnitt),
            b"WETTKAMPF" => (R_WETTKAMPF, Self::handle_wettkampf),
            b"VERANSTALTUNGSORT" => (R_VERANSTALTUNGSORT, Self::handle_veranstaltungsort),
            b"AUSSCHREIBUNGIMNETZ" => (R_AUSSCHREIBUNGIMNETZ, Self::handle_ausschreibungimnetz),
            b"VERANSTALTER" => (R_VERANSTALTER, Self::handle_veranstalter),
            b"AUSRICHTER" => (R_AUSRICHTER, Self::handle_ausrichter),
            b"MELDEADRESSE" => (R_MELDEADRESSE, Self::handle_meldeadresse),
            b"MELDESCHLUSS" => (R_MELDESCHLUSS, Self::handle_meldeschluss),
            b"BANKVERBINDUNG" => (R_BANKVERBINDUNG, Self::handle_bankverbindung),
            b"LASTSCHRIFT" => (R_LASTSCHRIFT, Self::handle_lastschrift),
            b"BESONDERES" => (R_BESONDERES, Self::handle_besonderes),
            b"NACHWEIS" => (R_NACHWEIS, Self::handle_nachweis),
            b"WERTUNG" => (R_WERTUNG, Self::handle_wertung),
            b"PFLICHTZEIT" => (R_PFLICHTZEIT, Self::handle_pflichtzeit),
            b"MELDEGELD" => (R_MELDEGELD, Self::handle_meldegeld),
            b"VEREIN" => (R_VEREIN, Self::handle_verein),
            b"ANSPRECHPARTNER" => (R_ANSPRECHPARTNER, Self::handle_ansprechpartner),
            b"KARIMELDUNG" => (R_KARIMELDUNG, Self::handle_karimeldung),
            b"KARIABSCHNITT" => (R_KARIABSCHNITT, Self::handle_kariabschnitt),
            b"TRAINER" => (R_TRAINER, Self::handle_trainer),
            b"PNMELDUNG" => (R_PNMELDUNG, |p, l, f, base| p.handle_person_record(l, f, base, true)),
            b"PERSON" => (R_PERSON, |p, l, f, base| p.handle_person_record(l, f, base, false)),
            b"HANDICAP" => (R_HANDICAP, Self::handle_handicap),
            b"STARTPN" => (R_STARTPN, Self::handle_startpn),
            b"STMELDUNG" | b"STAFFEL" => (R_STAFFEL_DEF, Self::handle_staffel_def),
            b"STARTST" => (R_STARTST, Self::handle_startst),
            b"STAFFELPERSON" => (R_STAFFELPERSON, Self::handle_staffelperson),
            b"KAMPFGERICHT" => (R_KAMPFGERICHT, Self::handle_kampfgericht),
            b"PERSONENERGEBNIS" => (R_PERSONENERGEBNIS, Self::handle_personenergebnis),
            b"PNERGEBNIS" => (R_PNERGEBNIS, Self::handle_pnergebnis),
            b"STERGEBNIS" => (R_STERGEBNIS, Self::handle_stergebnis),
            b"STAFFELERGEBNIS" => (R_STAFFELERGEBNIS, Self::handle_staffelergebnis),
            b"PNZWISCHENZEIT" => (R_PNZWISCHENZEIT, Self::handle_pnzwischenzeit),
            b"STZWISCHENZEIT" => (R_STZWISCHENZEIT, Self::handle_stzwischenzeit),
            b"PNREAKTION" => (R_PNREAKTION, |p, l, f, base| p.handle_reaction(l, f, base, true, "PNREAKTION")),
            b"STABLOESE" => (R_STABLOESE, |p, l, f, base| p.handle_reaction(l, f, base, false, "STABLOESE")),
            _ => {
                self.diags.push(
                    Severity::Warning,
                    Span::new(offset, offset + colon),
                    "DSV8_UNKNOWN_RECORD",
                    || format!("unknown record type {:?}", String::from_utf8_lossy(rt)),
                );
                return;
            }
        };
        if let Some(list) = self.list_type
            && ALLOWED[list as usize] & (1u64 << id) == 0
        {
            self.diags.push(
                Severity::Warning,
                Span::new(offset, offset + colon),
                "DSV8_UNEXPECTED_RECORD",
                || format!(
                    "record {} is not part of a {} list",
                    String::from_utf8_lossy(rt),
                    list.label()
                ),
            );
        }
        handler(self, line, fields, base);
    }
}
