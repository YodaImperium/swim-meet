//! Line structure: `RECORDTYPE:field;field;...` — the record type is the
//! keyword before the first `:` (e.g. `WETTKAMPF`, `VEREIN`, `PNERGEBNIS`),
//! the rest is a `;`-separated field list. Lines starting with `(*` are
//! comments; `DATEIENDE` marks end of file. Times use a decimal comma
//! DSV8 — the line-based format of the Deutscher Schwimm-Verband.
//!
//! (`00:01:00,82`). (SDIF, by contrast, is genuinely fixed-width.)
//! The struct below is the intended shape of the parser; the `todo!()`s are
//! the parts left to implement.

// Frame only — these go away as the parser is implemented.
#![allow(dead_code, unused_imports, unused_variables, unused_mut)]

use std::collections::HashMap;
use std::error;
use std::str::FromStr;

use chrono::NaiveDate;

use super::common::{self, Fields, Lines};
use super::{Codec, ParseOptions, ParseReport};
use crate::codecs::common::{parse_u16, parse_u32, swim_time_to_millis};
use crate::diagnostics::{DiagnosticCollector, ParseError, Severity, Span};
use crate::model::Gender::{self, Male};
use crate::model::{
    Athlete, AthleteId, Club, ClubId, Course, Entry, EntryId, Event, EventId, Meet, Session,
    Stroke, SwimTime, Timing,
};

/// The list type named by the mandatory `FORMAT:<list type>;<version>;` record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ListType {
    Melde,      // MELDELISTE
    Definition, // WETTKAMPFDEFINITIONSLISTE
    Ergebnis,   // WETTKAMPFERGEBNISLISTE
    Other,
}

impl ListType {
    fn from_bytes(raw: &[u8]) -> Option<Self> {
        match raw {
            b" Vereinsmeldeliste" => Some(Self::Melde),
            b"WETTKAMPFDEFINITIONSLISTE" => Some(Self::Definition),
            b"WETTKAMPFERGEBNISLISTE" => Some(Self::Ergebnis),
            _ => None,
        }
    }
}

impl Gender {
    fn from_bytes(raw: &[u8]) -> Option<Self> {
        match raw {
            b"M" => Some(Self::Male),
            b"W" => Some(Self::Female),
            b"X" => Some(Self::Other),
            _ => None,
        }
    }
}

impl Timing {
    fn from_bytes(raw: &[u8]) -> Option<Self> {
        match raw {
            b"AUTOMATISCH" => Some(Self::AUTOMATIC),
            b"HANDZEIT" => Some(Self::MANUAL),
            b"HALBAUTOMATISCH" => Some(Self::SEMIAUTOMATIC),
            _ => None,
        }
    }
}

impl Stroke {
    fn from_bytes(raw: &[u8]) -> Option<Self> {
        match raw {
            b"F" => Some(Self::Freestyle),
            b"R" => Some(Self::Back),
            b"B" => Some(Self::Breast),
            b"S" => Some(Self::Fly),
            b"L" => Some(Self::IM),
            b"X" => Some(Self::Special),
            _ => None,
        }
    }
}

/// The DSV8 codec.
pub struct Dsv8;

impl Codec for Dsv8 {
    fn name(&self) -> &'static str {
        "DSV8"
    }

    fn parse(&self, input: &[u8], options: &ParseOptions) -> Result<ParseReport, ParseError> {
        let text = common::decode_input(input, options.encoding);
        let diags = DiagnosticCollector::new(text.as_bytes(), options.max_diagnostics);
        let parser = Parser {
            lines: Lines::new(text.as_bytes()),
            input: &text,
            options,
            diags,
            list_type: None,
            format_version: None,
            has_erzeuger: false,
            name: "".to_string(),
            location: "".to_string(),
            sessions: Vec::new(),
            timing: Timing::MANUAL,
            club_by_code: HashMap::new(),
            event_by_number: HashMap::new(),
            athlete_by_start_no: HashMap::new(),
            clubs: Vec::new(),
            athletes: Vec::new(),
            events: Vec::new(),
            entries: Vec::new(),
        };
        parser.run()
    }
}

/// Scan state for one parse run: owns the decoded input slice, the position,
/// the diagnostics collector, and the arenas under construction.
struct Parser<'a> {
    lines: Lines<'a>,
    input: &'a str,
    options: &'a ParseOptions,
    diags: DiagnosticCollector,
    list_type: Option<ListType>,
    format_version: Option<u32>,
    has_erzeuger: bool,
    name: String,
    location: String,
    timing: Timing,
    sessions: Vec<Session>,
    club_by_code: HashMap<String, ClubId>,
    event_by_number: HashMap<u16, EventId>,
    athlete_by_start_no: HashMap<u32, AthleteId>,
    clubs: Vec<Club>, // arenas / intermediate record storage for the Meet under construction
    athletes: Vec<Athlete>,
    events: Vec<Event>,
    entries: Vec<Entry>,
}

impl<'a> Parser<'a> {
    fn run(mut self) -> Result<ParseReport, ParseError> {
        // while let Some((offset, line)) = self.next_line() {
        //     self.dispatch(offset, line);
        // }
        // self.finish()
        while let Some((offset, line)) = self.next_line() {
            self.dispatch(offset, line);
        }
        self.finish()
    }

    fn next_line(&mut self) -> Option<(usize, &'a [u8])> {
        self.lines.next()
    }

    fn require<'f>(
        &mut self,
        fields: &mut Fields<'f>,
        base: usize,
        end: usize,
        name: &'static str,
    ) -> Option<(usize, &'f [u8])> {
        match fields.next() {
            Some((rel, raw)) if !raw.trim_ascii().is_empty() => Some((rel, raw)), //ONLY TRIMS WHITESPACE IN ASCII, but fine as this is space
            Some((rel, raw)) => {
                self.diags.push(
                    Severity::Error,
                    Span::new(base + rel, base + rel + raw.len()),
                    "DSV8_MISSING_FIELD",
                    format!("required field {name} is empty"),
                );
                None
            }
            None => {
                self.diags.push(
                    Severity::Error,
                    Span::new(end, end),
                    "DSV8_MISSING_FIELD",
                    format!("required field {name} is missing"),
                );
                None
            }
        }
    }

    fn require_u32(
        &mut self,
        fields: &mut Fields,
        base: usize,
        end: usize,
        name: &'static str,
    ) -> Option<u32> {
        let Some((rel, raw)) = self.require(fields, base, end, name) else {
            return None;
        };
        match common::parse_u32(raw) {
            Some(v) => Some(v),
            None => {
                self.diags.push(
                    Severity::Error,
                    Span::new(base + rel, base + rel + raw.len()),
                    "DSV8_INVALID_FIELD",
                    format!("{name} {:?} is not a number", String::from_utf8_lossy(raw)),
                );
                None
            }
        }
    }

    fn require_u16(
        &mut self,
        fields: &mut Fields,
        base: usize,
        end: usize,
        name: &'static str,
    ) -> Option<u16> {
        let Some((rel, raw)) = self.require(fields, base, end, name) else {
            return None;
        };
        match common::parse_u16(raw) {
            Some(v) => Some(v),
            None => {
                self.diags.push(
                    Severity::Error,
                    Span::new(base + rel, base + rel + raw.len()),
                    "DSV8_INVALID_FIELD",
                    format!("{name} {:?} is not a number", String::from_utf8_lossy(raw)),
                );
                None
            }
        }
    }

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

    /// Split `line` at the first `:` (see `common::split_record_type`) into
    /// the record-type keyword and the record body, then split the body into
    /// `;`-separated fields (see `common::Fields`) and dispatch on the
    /// keyword. Each record type gets its own handler that parses the field
    /// slices and records data into the arenas. Field spans are relative to
    /// `line`; add `offset` to get absolute spans for diagnostics.
    fn dispatch(&mut self, offset: usize, line: &'a [u8]) {
        // Blank lines and `(* ... *)` comments carry no record.
        if line.is_empty() || line.starts_with(b"(*") {
            return;
        }
        let Some(colon) = memchr::memchr(b':', line) else {
            return; // e.g. DATEIENDE
        };
        let record_type = &line[..colon];
        let body = &line[colon + 1..];
        match record_type {
            b"FORMAT" => self.handle_format(body, offset + colon + 1),
            b"ERZEUGER" => self.handle_erzeuger(body, offset + colon + 1),
            b"VERANSTALTUNG" => self.handle_veranstaltung(body, offset + colon + 1),
            b"WETTKAMPF" => self.handle_wettkampf(body, offset + colon + 1),
            b"VEREIN" => self.handle_verein(body, offset + colon + 1),
            b"ANSPRECHPARTNER" => self.handle_ansprechpartner(body, offset + colon + 1),
            b"ABSCHNITT" => self.handle_abschnitt(body, offset + colon + 1),
            b"PNMELDUNG" => self.handle_pnmeldung(body, offset + colon + 1),
            b"STARTPN" => self.handle_startpn(body, offset + colon + 1),
            _ => self.diags.push(
                Severity::Warning,
                Span::new(offset, offset + colon),
                "DSV8_Unknown_Record",
                format!(
                    "unknown record type {:?}",
                    String::from_utf8_lossy(record_type)
                ),
            ),
        }
    }

    fn handle_format(&mut self, body: &'a [u8], body_offset: usize) {
        let mut fields = Fields::new(body);
        let end = body_offset + body.len();

        // Field 1 (mandatory): list type, e.g. WETTKAMPFERGEBNISLISTE.
        let Some((rel, listart)) = self.require(&mut fields, body_offset, end, "Listart") else {
            return;
        };
        let list_type = match ListType::from_bytes(listart) {
            Some(list_type) => list_type,
            None => {
                self.diags.push(
                    Severity::Error,
                    Span::new(body_offset, body_offset + rel),
                    "code",
                    "Unknown Format",
                );
                return;
            }
        };

        // Field 2 (mandatory): format version; only 8 is DSV8.
        let Some((rel, field)) = self.require(&mut fields, body_offset, end, "Version") else {
            return;
        };
        match common::parse_u32(field) {
            Some(8) => self.format_version = Some(8),
            Some(v) => {
                self.diags.push(
                    Severity::Info,
                    Span::new(body_offset, body_offset + rel),
                    "DSV8_VERSION_MISMATCH",
                    "Found version != 8; continuing anyway",
                );
            }
            None => {
                self.diags.push(
                    Severity::Error,
                    Span::new(body_offset, body_offset + rel),
                    "DSV8_PARSING",
                    "Could not read field: Verssion",
                );
                return;
            }
        }

        // Anything left over: a single trailing empty field from `...;8;` is
        // fine, non-empty extras are suspicious.
        for (rel, extra) in fields {
            if !extra.is_empty() {
                self.diags.push(
                    Severity::Warning,
                    Span::new(body_offset + rel, body_offset + rel + extra.len()),
                    "DSV8_FORMAT_EXTRA_FIELD",
                    format!(
                        "unexpected extra FORMAT field {:?}",
                        String::from_utf8_lossy(extra)
                    ),
                );
            }
        }
        self.list_type = Some(list_type);
    }

    fn handle_erzeuger(&mut self, body: &'a [u8], body_offset: usize) {
        if self.has_erzeuger {
            return;
        }
        let mut fields = Fields::new(body);
        let end = body_offset + body.len();

        let has_all_three = self
            .require(&mut fields, body_offset, end, "Name")
            .is_some()
            && self
                .require(&mut fields, body_offset, end, "Version")
                .is_some()
            && self
                .require(&mut fields, body_offset, end, "E-Mail")
                .is_some();
        if has_all_three {
            self.has_erzeuger = true;
        } else {
            self.diags.push(
                Severity::Error,
                Span::new(body_offset, body_offset),
                "DSV8_MISSING_FIELD",
                "ERZEUGER: One or multiple fields are missing",
            );
        }
    }

    fn handle_veranstaltung(&mut self, body: &'a [u8], body_offset: usize) {
        let mut fields = Fields::new(body);
        let end = body_offset + body.len();

        let Some((rel, bezeichnung)) = self.require(&mut fields, body_offset, end, "Bezeichnung")
        else {
            return;
        };
        let Some((rel, ort)) = self.require(&mut fields, body_offset, end, "Ort") else {
            return;
        };
        let Some(bahnlaenge) = self.require_u32(&mut fields, body_offset, end, "Bahnlänge") else {
            return;
        };
        let Some((rel, zeitmessung)) = self.require(&mut fields, body_offset, end, "Zeitmessung")
        else {
            return;
        };

        self.name = String::from_utf8_lossy(bezeichnung).into_owned();
    }

    fn handle_abschnitt(&mut self, body: &'a [u8], body_offset: usize) {
        let mut fields = Fields::new(body);
        let end = body_offset + body.len();

        let Some(nummer) = self.require_u16(&mut fields, body_offset, end, "Abschnittsnr.") else {
            return;
        };
        let Some((_, date)) = self.require(&mut fields, body_offset, end, "Abschnittsdatum") else {
            return;
        };
        let Some((_, time)) = self.require(&mut fields, body_offset, end, "Anfangszeit") else {
            return;
        };
        let Some((_, relative)) = self.optional(&mut fields, "Relative Angabe") else {
            return;
        };

        self.sessions.push(Session {
            number: nummer,
            date: NaiveDate::parse_from_str(&String::from_utf8_lossy(date), "%d.%m.%Y").unwrap(),
            events: Vec::new(),
        });
    }

    fn handle_wettkampf(&mut self, body: &'a [u8], body_offset: usize) {
        let mut fields = Fields::new(body);
        let end = body_offset + body.len();

        let Some((rel, wk_nummer)) = self.require(&mut fields, body_offset, end, "Wettkampfnr.")
        else {
            return;
        };
        let Some((rel, wk_art)) = self.require(&mut fields, body_offset, end, "Wettkampfart")
        else {
            return;
        };
        let Some((rel, abschnitt_nr)) =
            self.require(&mut fields, body_offset, end, "Abschnittsnr.")
        else {
            return;
        };
        let Some((rel, n_starter)) = self.require(&mut fields, body_offset, end, "Anzahl Starter")
        else {
            return;
        };
        let Some((rel, einzelstrecke)) =
            self.require(&mut fields, body_offset, end, "Einzehlstrecke")
        else {
            return;
        };
        let Some((rel, technik)) = self.require(&mut fields, body_offset, end, "Technik") else {
            return;
        };
        let Some((rel, ausuebung)) = self.require(&mut fields, body_offset, end, "Ausuebung")
        else {
            return;
        };
        let Some((rel, geschlecht)) = self.require(&mut fields, body_offset, end, "Geschlecht")
        else {
            return;
        };
        let _ = self.optional(&mut fields, "Qualifikations-WK");
        let _ = self.optional(&mut fields, "Qualifikations-WK-Art");

        let gender = match Gender::from_bytes(geschlecht) {
            Some(gender) => gender,
            None => {
                self.diags.push(
                    Severity::Warning,
                    Span::new(body_offset, body_offset),
                    "code",
                    "message",
                );
                Gender::Other
            }
        };

        let number = parse_u16(wk_nummer).unwrap();
        let id = EventId(self.events.len() as u32);
        self.events.push(Event {
            id: id,
            number: number,
            distance_m: parse_u16(einzelstrecke).unwrap(),
            stroke: Stroke::from_bytes(technik).unwrap(),
            gender: gender,
            heats: Vec::new(),
        });
        self.event_by_number.insert(number, id);
    }

    fn handle_verein(&mut self, body: &'a [u8], body_offset: usize) {
        let mut fields = Fields::new(body);
        let end = body_offset + body.len();

        let Some((rel, vereinsbezeichnung)) =
            self.require(&mut fields, body_offset, end, "Vereinsbezeichnung")
        else {
            return;
        };
        let Some((rel, vereinskennzahl)) =
            self.require(&mut fields, body_offset, end, "Vereinskennzahl")
        else {
            return;
        };
        let Some((rel, lsn)) = self.require(&mut fields, body_offset, end, "LSN") else {
            return;
        };
        let Some((rel, wa_country)) = self.require(&mut fields, body_offset, end, "WA-Land") else {
            return;
        };
        let billing = self
            .optional(&mut fields, "Lastschrift")
            .map(|(_rel, lastschrift)| String::from_utf8_lossy(lastschrift).into_owned());

        let key = String::from_utf8_lossy(vereinskennzahl).into_owned();
        if let Some(&existing) = self.club_by_code.get(&key) {
            return;
        }

        let id = ClubId(self.clubs.len() as u32);

        self.clubs.push(Club {
            id: id,
            code: String::from_utf8_lossy(vereinskennzahl).into_owned(),
            name: String::from_utf8_lossy(vereinsbezeichnung).into_owned(),
            nation: Self::parse_wa_country_3(wa_country),
            parent: String::from_utf8_lossy(lsn).into_owned(),
            billing,
        });
        self.club_by_code.insert(key, id);
    }

    fn handle_ansprechpartner(&mut self, body: &'a [u8], body_offset: usize) {
        self.diags.push(
            Severity::Info,
            Span::new(body_offset, body_offset),
            "DSV8_SKIPPED",
            "Ansprechpartner doesn't exist in data model yet.",
        );
        return;
    }

    fn handle_karimeldung(&mut self, body: &'a [u8], body_offset: usize) {
        let mut fields = Fields::new(body);
        let end = body_offset + body.len();

        let Some(nummer) = self.require_u32(&mut fields, body_offset, end, "Nummer") else {
            return;
        };
        let Some((rel, name)) = self.require(&mut fields, body_offset, end, "Name") else {
            return;
        };
        let Some((rel, gruppe)) = self.require(&mut fields, body_offset, end, "Gruppe") else {
            return;
        };
    }

    fn handle_pnmeldung(&mut self, body: &'a [u8], body_offset: usize) {
        let mut fields = Fields::new(body);
        let end = body_offset + body.len();

        let Some((rel, name)) = self.require(&mut fields, body_offset, end, "Name") else {
            return;
        };
        let Some((rel, dsv_id)) = self.require(&mut fields, body_offset, end, "DSV-ID") else {
            return;
        };
        let Some(start_no) = self.require_u32(&mut fields, body_offset, end, "Veranstaltungs-ID")
        else {
            return;
        };
        let Some((rel, geschlecht)) = self.require(&mut fields, body_offset, end, "Geschlecht")
        else {
            return;
        };
        let Some(birth_year) = self.require_u16(&mut fields, body_offset, end, "Jahrgang") else {
            return;
        };

        let id = AthleteId(self.athletes.len() as u32);
        let name_str = String::from_utf8_lossy(name).into_owned();
        let (first_name, last_name) = name_str.split_once(" ").unwrap_or((&name_str, " "));

        let gender = match Gender::from_bytes(geschlecht) {
            Some(gender) => gender,
            None => {
                self.diags.push(
                    Severity::Warning,
                    Span::new(body_offset, body_offset),
                    "code",
                    "message",
                );
                Gender::Other
            }
        };

        self.athletes.push(Athlete {
            id: id,
            club_id: self.clubs.last().unwrap().id,
            start_no: start_no,
            first_name: first_name.to_string(), // CHANGE TO COPYLESS VERSION LATER
            last_name: last_name.to_string(),   // CHANGE TO COPYLESS VERSION LATER
            birth_year,
            gender: gender,
        });
        self.athlete_by_start_no.insert(start_no, id);
    }

    fn handle_startpn(&mut self, body: &'a [u8], body_offset: usize) {
        let mut fields = Fields::new(body);
        let end = body_offset + body.len();

        let Some(start_no) = self.require_u32(
            &mut fields,
            body_offset,
            end,
            "Veranstaltungs-ID des Schwimmers",
        ) else {
            return;
        };
        let Some(event_no) = self.require_u16(&mut fields, body_offset, end, "Wettkampfnummer")
        else {
            return;
        };
        let Some((_rel, _meldezeit)) = self.require(&mut fields, body_offset, end, "Meldezeit")
        else {
            return;
        };

        let Some(&event_id) = self.event_by_number.get(&event_no) else {
            return;
        };
        let Some(&athlete_id) = self.athlete_by_start_no.get(&start_no) else {
            return;
        };

        self.entries.push(Entry {
            id: EntryId(self.entries.len() as u32),
            event_id: event_id,
            athlete_id: athlete_id,
            seed_time: SwimTime { millis: 0 },
            heat_lane: None,
        });
    }

    fn parse_wa_country_3(src: &[u8]) -> [u8; 3] {
        let mut out = [0u8; 3];
        let len = src.len().min(3);
        out[..len].copy_from_slice(&src[..len]);
        out
    }

    /// Resolve cross-references (entry -> athlete -> club), build the final
    /// `Meet`, and enforce strict mode (first error-severity diagnostic
    /// becomes `Err(ParseError)`).
    fn finish(self) -> Result<ParseReport, ParseError> {
        let diagnostics = self.diags.into_vec();
        if self.options.strict && diagnostics.iter().any(|d| d.severity == Severity::Error) {
            return Err(ParseError { diagnostics });
        }
        let meet = Meet {
            name: self.name, // until a VERANSTALTUNG handler lands
            location: self.location,
            course: Course::Short25m, // until the course is parsed
            timing: self.timing,
            clubs: self.clubs,
            athletes: self.athletes,
            sessions: self.sessions,
            entries: self.entries,
            results: Vec::new(),
        };
        Ok(ParseReport { meet, diagnostics })
    }
}
