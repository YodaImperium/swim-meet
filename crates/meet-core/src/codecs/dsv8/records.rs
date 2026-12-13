//! Registration-list and result-list record handlers plus `finish` for the
//! DSV8 parser. Same module tree as `dsv8.rs`, so private fields of
//! [`super::Parser`] are accessible.

use std::borrow::Cow;

use super::{
    in_set, parse_event_kind, parse_gender, parse_jgak, parse_jn, parse_role, parse_swim_time,
    parse_u32, split_name, text, wa3, AthleteInput, ListType, Parser, ROLE_CODES,
};
use crate::codecs::common::Fields;
use crate::diagnostics::{Severity, Span};
use crate::model::{EntrySubject, JudgeAssignment, RelayMember, SwimTime};

impl<'a> Parser<'a> {
    // ----- registration list (Vereinsmeldeliste) ---------------------------

    pub(super) fn handle_verein(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();

        let Some((_, name_raw)) = self.require(&mut f, base, end, "Vereinsbezeichnung") else {
            return;
        };
        let Some((rel, kenn_raw, kennzahl)) =
            self.require_u32(&mut f, base, end, "Vereinskennzahl")
        else {
            return;
        };
        let Some((_, lsv_raw, _lsv)) =
            self.require_u32(&mut f, base, end, "Landesschwimmverband")
        else {
            return;
        };
        let Some((_, wa_raw)) = self.require(&mut f, base, end, "WA-Nationenkürzel") else {
            return;
        };
        let lastschrift = self
            .optional_value(&mut f, base, "Lastschrift", parse_jn, "J or N")
            .map(|(_, _, v)| Cow::Borrowed(if v { "J" } else { "N" }));
        self.expect_end(&mut f, base, "VEREIN");

        if kennzahl > 9_999 {
            self.diags.push(
                Severity::Warning,
                Self::span(base, rel, kenn_raw),
                "DSV8_INVALID_FIELD",
                format!("Vereinskennzahl {kennzahl} is not 4-digit"),
            );
        }
        if self.club_by_kennzahl.contains_key(&kennzahl) {
            self.diags.push(
                Severity::Warning,
                Self::span(base, rel, kenn_raw),
                "DSV8_DUPLICATE_CLUB",
                format!("duplicate Vereinskennzahl {kennzahl}; keeping the first"),
            );
            return;
        }
        self.upsert_club(
            kennzahl,
            text(kenn_raw),
            text(name_raw),
            wa3(wa_raw),
            text(lsv_raw),
            lastschrift,
        );
    }

    pub(super) fn handle_ansprechpartner(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        if let Some(contact) = self.read_contact(&mut f, base, end, true) {
            self.expect_end(&mut f, base, "ANSPRECHPARTNER");
            self.contact = Some(contact);
        }
    }

    pub(super) fn handle_karimeldung(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((rel, nr_raw, nummer)) = self.require_u32(&mut f, base, end, "Nummer Kampfrichter")
        else {
            return;
        };
        let Some((_, name_raw)) = self.require(&mut f, base, end, "Name") else {
            return;
        };
        let Some((rel2, gruppe_raw)) = self.require(&mut f, base, end, "Kampfrichtergruppe")
        else {
            return;
        };
        if !in_set(gruppe_raw, &[b"WKR", b"AUS", b"SCH", b"SPR"]) {
            self.diags.push(
                Severity::Warning,
                Self::span(base, rel2, gruppe_raw),
                "DSV8_INVALID_FIELD",
                format!(
                    "unknown Kampfrichtergruppe {:?}",
                    String::from_utf8_lossy(gruppe_raw.trim_ascii())
                ),
            );
        }
        let gender = self
            .optional_value(&mut f, base, "Geschlecht des Kampfrichters", parse_gender, "M/W/D")
            .map(|(_, _, v)| v);
        self.expect_end(&mut f, base, "KARIMELDUNG");

        if self.official_by_ext.contains_key(&nummer) {
            self.diags.push(
                Severity::Warning,
                Self::span(base, rel, nr_raw),
                "DSV8_DUPLICATE_OFFICIAL",
                format!("duplicate Kampfrichter nr {nummer}; keeping the first"),
            );
            return;
        }
        let (first, last) = split_name(name_raw);
        let id = crate::model::OfficialId(self.officials.len() as u32);
        self.official_by_ext.insert(nummer, self.officials.len());
        self.officials.push(crate::model::Official {
            official_id: id,
            external_no: nummer,
            first_name: first,
            last_name: last,
            gender,
            group: text(gruppe_raw),
            assignments: Vec::new(),
        });
    }

    pub(super) fn handle_kariabschnitt(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((rel, nr_raw, nummer)) = self.require_u32(&mut f, base, end, "Nummer Kampfrichter")
        else {
            return;
        };
        let Some((_, _, abschnitt)) = self.require_u16(&mut f, base, end, "Abschnittsnummer")
        else {
            return;
        };
        let wish = self
            .optional_value(&mut f, base, "Einsatzwunsch", parse_role, "a role code")
            .map(|(_, _, v)| v);
        self.expect_end(&mut f, base, "KARIABSCHNITT");

        let Some(&idx) = self.official_by_ext.get(&nummer) else {
            self.diags.push(
                Severity::Error,
                Self::span(base, rel, nr_raw),
                "DSV8_UNKNOWN_REF",
                format!("KARIABSCHNITT: unknown Kampfrichter nr {nummer}"),
            );
            return;
        };
        if !self.session_by_number.contains_key(&abschnitt) {
            self.diags.push(
                Severity::Warning,
                Span::new(base, end),
                "DSV8_UNKNOWN_REF",
                format!("KARIABSICHT: unknown Abschnittsnr. {abschnitt}"),
            );
        }
        self.officials[idx].assignments.push(crate::model::OfficialAssignment {
            session: abschnitt,
            wish,
        });
    }

    pub(super) fn handle_trainer(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((rel, nr_raw, nummer)) = self.require_u32(&mut f, base, end, "Nummer Trainer")
        else {
            return;
        };
        let Some((_, name_raw)) = self.require(&mut f, base, end, "Name") else {
            return;
        };
        let gender = self
            .optional_value(&mut f, base, "Geschlecht des Trainers", parse_gender, "M/W/D")
            .map(|(_, _, v)| v);
        self.expect_end(&mut f, base, "TRAINER");

        if self.coach_by_ext.contains_key(&nummer) {
            self.diags.push(
                Severity::Warning,
                Self::span(base, rel, nr_raw),
                "DSV8_DUPLICATE_COACH",
                format!("duplicate Trainer nr {nummer}; keeping the first"),
            );
            return;
        }
        let (first, last) = split_name(name_raw);
        let id = crate::model::CoachId(self.coaches.len() as u32);
        self.coach_by_ext.insert(nummer, id);
        self.coaches.push(crate::model::Coach {
            coach_id: id,
            external_no: nummer,
            first_name: first,
            last_name: last,
            gender,
        });
    }

    /// PNMELDUNG (registration list, 10 fields incl. trainer nr) and PERSON
    /// (club result list, 9 fields — no trainer number).
    pub(super) fn handle_person_record(&mut self, body: &'a [u8], base: usize, is_pnmeldung: bool) {
        let record = if is_pnmeldung { "PNMELDUNG" } else { "PERSON" };
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((_, name_raw)) = self.require(&mut f, base, end, "Name") else {
            return;
        };
        let Some((_, _, dsv_id)) = self.require_u32(&mut f, base, end, "DSV-ID Schwimmer") else {
            return;
        };
        let Some((rel, ext_raw, ext)) =
            self.require_u32(&mut f, base, end, "Veranstaltungs-ID des Schwimmers")
        else {
            return;
        };
        let Some((_, _, gender)) =
            self.require_value(&mut f, base, end, "Geschlecht", parse_gender, "M/W/D/X")
        else {
            return;
        };
        let Some((_, _, birth_year)) = self.require_u16(&mut f, base, end, "Jahrgang") else {
            return;
        };
        let age_class = self
            .optional_value(&mut f, base, "Altersklasse", parse_jgak, "a JGAK")
            .map(|(_, _, v)| v);
        let coach_id = if is_pnmeldung {
            match self.optional_value(&mut f, base, "Nummer Trainer", parse_u32, "a number") {
                Some((rel, nr_raw, no)) => if let Some(&id) = self.coach_by_ext.get(&no) { Some(id) } else {
                    self.diags.push(
                        Severity::Warning,
                        Self::span(base, rel, nr_raw),
                        "DSV8_UNKNOWN_REF",
                        format!("unknown Trainer nr {no}"),
                    );
                    None
                },
                None => None,
            }
        } else {
            None
        };
        let nats = self.read_nationalities(&mut f);
        self.expect_end(&mut f, base, record);

        let club_id = if let Some(club) = self.clubs.last() {
            club.id
        } else {
            self.diags.push(
                Severity::Error,
                Self::span(base, rel, ext_raw),
                "DSV8_UNKNOWN_REF",
                format!("{record}: no VEREIN record before this athlete"),
            );
            return;
        };
        if is_pnmeldung && self.athlete_by_ext.contains_key(&ext) {
            self.diags.push(
                Severity::Warning,
                Self::span(base, rel, ext_raw),
                "DSV8_DUPLICATE_ATHLETE",
                format!("duplicate Veranstaltungs-ID {ext}; keeping the first"),
            );
            return;
        }
        let (first, last) = split_name(name_raw);
        self.upsert_athlete(AthleteInput {
            club_id,
            dsv_id,
            ext_id: ext,
            first_name: first,
            last_name: last,
            birth_year,
            age_class,
            gender,
            nationalities: nats,
            coach_id,
        });
    }

    pub(super) fn handle_handicap(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((rel, ext_raw, ext)) =
            self.require_u32(&mut f, base, end, "Veranstaltungs-ID des Schwimmers")
        else {
            return;
        };
        let _dbs = self.optional(&mut f, "DBS-ID");
        let _ipc = self.optional(&mut f, "IPC-ID");
        let _sk = self.require(&mut f, base, end, "Startklasse");
        let _skb = self.require(&mut f, base, end, "Startklasse Brust");
        let _skl = self.require(&mut f, base, end, "Startklasse Lagen");
        let _exc = self.optional(&mut f, "Exceptions");
        self.expect_end(&mut f, base, "HANDICAP");
        if !self.athlete_by_ext.contains_key(&ext) {
            self.diags.push(
                Severity::Error,
                Self::span(base, rel, ext_raw),
                "DSV8_UNKNOWN_REF",
                format!("HANDICAP: unknown Veranstaltungs-ID {ext}"),
            );
        }
    }

    pub(super) fn handle_startpn(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((rel, ext_raw, ext)) =
            self.require_u32(&mut f, base, end, "Veranstaltungs-ID des Schwimmers")
        else {
            return;
        };
        let Some((rel2, wk_raw, wk)) = self.require_u16(&mut f, base, end, "Wettkampfnummer")
        else {
            return;
        };
        let seed = self
            .optional_value(&mut f, base, "Meldezeit", parse_swim_time, "a time HH:MM:SS,hh")
            .map_or(SwimTime { millis: 0 }, |(_, _, v)| v);
        self.expect_end(&mut f, base, "STARTPN");

        let Some(athlete_id) = self.athlete_by_ext(ext, Self::span(base, rel, ext_raw)) else {
            return;
        };
        let Some(event_id) = self.event_by_number(wk, Self::span(base, rel2, wk_raw)) else {
            return;
        };
        let key = (EntrySubject::Athlete(athlete_id), event_id);
        if let Some(&id) = self.entry_by_key.get(&key) {
            self.diags.push(
                Severity::Warning,
                Self::span(base, rel, ext_raw),
                "DSV8_DUPLICATE_ENTRY",
                format!("duplicate STARTPN for swimmer {ext} in Wettkampf {wk}; updating seed time"),
            );
            self.entries[id.0 as usize].seed_time = seed;
            return;
        }
        self.entry_for(EntrySubject::Athlete(athlete_id), event_id, seed);
    }

    /// STMELDUNG (registration list) / STAFFEL (club result list).
    pub(super) fn handle_staffel_def(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((_, _, team)) = self.require_u32(&mut f, base, end, "Nummer der Mannschaft")
        else {
            return;
        };
        let Some((rel, ext_raw, ext)) =
            self.require_u32(&mut f, base, end, "Veranstaltungs-ID der Staffel")
        else {
            return;
        };
        let Some((rel2, klasse_raw)) = self.require(&mut f, base, end, "Wertungsklasse Typ")
        else {
            return;
        };
        if !in_set(klasse_raw, &[b"JG", b"AK"]) {
            self.diags.push(
                Severity::Warning,
                Self::span(base, rel2, klasse_raw),
                "DSV8_INVALID_FIELD",
                format!(
                    "invalid Wertungsklasse {:?}",
                    String::from_utf8_lossy(klasse_raw.trim_ascii())
                ),
            );
        }
        let Some((_, min_raw)) = self.require(&mut f, base, end, "Mindest-Jahrgang/Altersklasse")
        else {
            return;
        };
        let max = self
            .optional_value(&mut f, base, "Maximale Jahrgang/Altersklasse", parse_jgak, "a JGAK")
            .map(|(_, _, v)| v);
        let name = self.optional(&mut f, "Name der Staffel").map(|(_, r)| text(r));
        self.expect_end(&mut f, base, "STMELDUNG/STAFFEL");

        if self.relay_by_ext.contains_key(&ext) {
            self.diags.push(
                Severity::Warning,
                Self::span(base, rel, ext_raw),
                "DSV8_DUPLICATE_RELAY",
                format!("duplicate Staffel-ID {ext}; keeping the first"),
            );
            return;
        }
        self.upsert_relay(
            team,
            ext,
            text(klasse_raw),
            text(min_raw),
            max,
            name,
        );
    }

    pub(super) fn handle_startst(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((rel, ext_raw, ext)) =
            self.require_u32(&mut f, base, end, "Veranstaltungs-ID der Staffel")
        else {
            return;
        };
        let Some((rel2, wk_raw, wk)) = self.require_u16(&mut f, base, end, "Wettkampfnummer")
        else {
            return;
        };
        let seed = self
            .optional_value(&mut f, base, "Meldezeit", parse_swim_time, "a time HH:MM:SS,hh")
            .map_or(SwimTime { millis: 0 }, |(_, _, v)| v);
        self.expect_end(&mut f, base, "STARTST");

        let Some(relay_id) = self.relay_by_ext(ext, Self::span(base, rel, ext_raw)) else {
            return;
        };
        let Some(event_id) = self.event_by_number(wk, Self::span(base, rel2, wk_raw)) else {
            return;
        };
        self.entry_for(EntrySubject::Relay(relay_id), event_id, seed);
    }

    /// STAFFELPERSON: 4 fields in the registration list (swimmer linked by
    /// Veranstaltungs-ID), 12 fields in the result lists (athlete identified
    /// inline by DSV-ID).
    pub(super) fn handle_staffelperson(&mut self, body: &'a [u8], base: usize) {
        let in_result_list =
            matches!(self.list_type, Some(ListType::ClubResult | ListType::MeetResult));
        if in_result_list {
            self.handle_staffelperson_result(body, base);
        } else {
            self.handle_staffelperson_melde(body, base);
        }
    }

    fn handle_staffelperson_melde(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((rel, ext_raw, ext)) =
            self.require_u32(&mut f, base, end, "Veranstaltungs-ID der Staffel")
        else {
            return;
        };
        let Some((rel2, wk_raw, wk)) = self.require_u16(&mut f, base, end, "Wettkampfnummer")
        else {
            return;
        };
        let Some((rel3, sw_raw, swimmer)) =
            self.require_u32(&mut f, base, end, "Veranstaltungs-ID des Schwimmers")
        else {
            return;
        };
        let Some((_, _, position)) = self.require_u32(
            &mut f,
            base,
            end,
            "Startnummer des Schwimmers innerhalb der Staffel",
        ) else {
            return;
        };
        self.expect_end(&mut f, base, "STAFFELPERSON");

        let Some(relay_id) = self.relay_by_ext(ext, Self::span(base, rel, ext_raw)) else {
            return;
        };
        let Some(event_id) = self.event_by_number(wk, Self::span(base, rel2, wk_raw)) else {
            return;
        };
        let Some(athlete_id) = self.athlete_by_ext(swimmer, Self::span(base, rel3, sw_raw)) else {
            return;
        };
        self.relays[relay_id.0 as usize].members.push(RelayMember {
            event_id,
            athlete_id: Some(athlete_id),
            position,
        });
    }

    fn handle_staffelperson_result(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((rel, ext_raw, ext)) =
            self.require_u32(&mut f, base, end, "Veranstaltungs-ID der Staffel")
        else {
            return;
        };
        let Some((_, _, wk)) = self.require_u16(&mut f, base, end, "Wettkampfnr.") else {
            return;
        };
        let Some((rel3, art_raw, kind)) =
            self.require_value(&mut f, base, end, "Wettkampfart", parse_event_kind, "V/Z/F/E/A/N")
        else {
            return;
        };
        let Some((_, name_raw)) = self.require(&mut f, base, end, "Name") else {
            return;
        };
        let Some((_, _, dsv_id)) = self.require_u32(&mut f, base, end, "DSV-ID Schwimmer") else {
            return;
        };
        let Some((_, _, position)) = self.require_u32(
            &mut f,
            base,
            end,
            "Startnummer des Schwimmers innerhalb der Staffel",
        ) else {
            return;
        };
        let _gender =
            self.require_value(&mut f, base, end, "Geschlecht", parse_gender, "M/W/D/X");
        let _jg = self.require_u16(&mut f, base, end, "Jahrgang");
        let _ak = self.optional_value(&mut f, base, "Altersklasse", parse_jgak, "a JGAK");
        let _nats = self.read_nationalities(&mut f);
        self.expect_end(&mut f, base, "STAFFELPERSON");

        let Some(relay_id) = self.relay_by_ext(ext, Self::span(base, rel, ext_raw)) else {
            return;
        };
        let Some(event_id) = self.event_by_key(wk, kind, Self::span(base, rel3, art_raw)) else {
            return;
        };
        let athlete_id = if dsv_id != 0 {
            self.athlete_by_dsv.get(&dsv_id).copied()
        } else {
            None
        };
        if athlete_id.is_none() {
            self.diags.push(
                Severity::Warning,
                Self::span(base, rel, ext_raw),
                "DSV8_UNKNOWN_REF",
                format!(
                    "STAFFELPERSON: no athlete with DSV-ID {dsv_id} ({:?})",
                    String::from_utf8_lossy(name_raw.trim_ascii())
                ),
            );
        }
        self.relays[relay_id.0 as usize].members.push(RelayMember {
            event_id,
            athlete_id,
            position,
        });
    }

    pub(super) fn handle_kampfgericht(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((_, _, session)) = self.require_u16(&mut f, base, end, "Abschnittsnr.") else {
            return;
        };
        let Some((rel, pos_raw)) = self.require(&mut f, base, end, "Position") else {
            return;
        };
        if !in_set(pos_raw, ROLE_CODES) {
            self.diags.push(
                Severity::Warning,
                Self::span(base, rel, pos_raw),
                "DSV8_INVALID_FIELD",
                format!(
                    "unknown Kampfrichter position {:?}",
                    String::from_utf8_lossy(pos_raw.trim_ascii())
                ),
            );
        }
        let Some((_, name_raw)) = self.require(&mut f, base, end, "Name Kampfrichter") else {
            return;
        };
        let Some((_, club_raw)) = self.require(&mut f, base, end, "Verein des Kampfrichters")
        else {
            return;
        };
        self.expect_end(&mut f, base, "KAMPFGERICHT");
        if !self.session_by_number.contains_key(&session) {
            self.diags.push(
                Severity::Warning,
                Span::new(base, end),
                "DSV8_UNKNOWN_REF",
                format!("KAMPFGERICHT: unknown Abschnittsnr. {session}"),
            );
        }
        self.judges.push(JudgeAssignment {
            session,
            position: text(pos_raw),
            name: text(name_raw),
            club: text(club_raw),
        });
    }
}
