//! Record handlers and `finish` for the DSV8 parser. Split out of `dsv8.rs`
//! purely for file size; same module tree, so private fields are accessible.

use super::{
    in_set, parse_amount_cents, parse_clock, parse_course, parse_date, parse_event_kind,
    parse_exercise, parse_gender, parse_jgak, parse_jn, parse_stroke, parse_swim_time, parse_timing,
    parse_u16, parse_u32, text, ListType, Parser,
};
use crate::codecs::common::Fields;
use crate::diagnostics::{Severity, Span};
use crate::model::{Event, EventId, Fee, Rating, RequiredTime, Session};

impl<'a> Parser<'a> {
    // ----- header records --------------------------------------------------

    pub(super) fn handle_format(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        self.seen_format = true;

        let Some((rel, raw)) = self.require(&mut f, base, end, "Listart") else {
            return;
        };
        match ListType::from_bytes(raw) {
            Some(list_type) => self.list_type = Some(list_type),
            None => self.diags.push(
                Severity::Error,
                Self::span(base, rel, raw),
                "DSV8_UNKNOWN_LIST_TYPE",
                format!("unknown Listart {:?}", String::from_utf8_lossy(raw.trim_ascii())),
            ),
        }

        let Some((rel, raw, version)) =
            self.require_value(&mut f, base, end, "Version", parse_u32, "a number")
        else {
            return;
        };
        if version == 8 {
            self.format_version = Some(8);
        } else {
            self.diags.push(
                Severity::Info,
                Self::span(base, rel, raw),
                "DSV8_VERSION_MISMATCH",
                format!("DSV standard version {version} != 8; continuing anyway"),
            );
        }
        self.expect_end(&mut f, base, "FORMAT");
    }

    pub(super) fn handle_erzeuger(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let _software = self.require(&mut f, base, end, "Software");
        let _version = self.require(&mut f, base, end, "Version");
        let _contact = self.require(&mut f, base, end, "Kontakt");
        self.expect_end(&mut f, base, "ERZEUGER");
    }

    pub(super) fn handle_veranstaltung(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();

        let Some((_, bezeichnung)) = self.require(&mut f, base, end, "Veranstaltungsbezeichnung")
        else {
            return;
        };
        let Some((_, ort)) = self.require(&mut f, base, end, "Veranstaltungsort") else {
            return;
        };
        let Some((_, _, course)) =
            self.require_value(&mut f, base, end, "Bahnlänge", parse_course, "a course length (16/20/25/33/50/FW/X)")
        else {
            return;
        };
        let Some((_, _, timing)) = self.require_value(
            &mut f,
            base,
            end,
            "Zeitmessung",
            parse_timing,
            "HANDZEIT/AUTOMATISCH/HALBAUTOMATISCH",
        ) else {
            return;
        };
        self.expect_end(&mut f, base, "VERANSTALTUNG");

        self.name = text(bezeichnung);
        self.location = text(ort);
        self.course = Some(course);
        self.timing = Some(timing);
    }

    pub(super) fn handle_veranstaltungsort(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some(contact) = self.read_contact(&mut f, base, end, false) else {
            return;
        };
        // Ort and Land are mandatory for VERANSTALTUNGSORT.
        if contact.city.is_none() || contact.country.is_none() {
            self.diags.push(
                Severity::Error,
                Span::new(base, end),
                "DSV8_MISSING_FIELD",
                "VERANSTALTUNGSORT: Ort and Land are required",
            );
            return;
        }
        self.expect_end(&mut f, base, "VERANSTALTUNGSORT");
        self.venue = Some(contact);
    }

    pub(super) fn handle_ausschreibungimnetz(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let _url = self.optional(&mut f, "Internetadresse");
        self.expect_end(&mut f, base, "AUSSCHREIBUNGIMNETZ");
    }

    pub(super) fn handle_veranstalter(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        if let Some((_, name)) = self.require(&mut f, base, end, "Name des Veranstalters") {
            self.organizer = text(name);
        }
        self.expect_end(&mut f, base, "VERANSTALTER");
    }

    pub(super) fn handle_ausrichter(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((_, org)) = self.require(&mut f, base, end, "Name des Ausrichters") else {
            return;
        };
        if let Some(contact) = self.read_contact(&mut f, base, end, true) {
            self.host = text(org);
            if self.contact.is_none() {
                self.contact = Some(contact);
            }
        }
        self.expect_end(&mut f, base, "AUSRICHTER");
    }

    pub(super) fn handle_meldeadresse(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let _contact = self.read_contact(&mut f, base, end, true);
        self.expect_end(&mut f, base, "MELDEADRESSE");
    }

    pub(super) fn handle_meldeschluss(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((_, _, date)) =
            self.require_value(&mut f, base, end, "Datum", parse_date, "a date TT.MM.JJJJ")
        else {
            return;
        };
        let Some((_, _, time)) =
            self.require_value(&mut f, base, end, "Uhrzeit", parse_clock, "a time HH:MM")
        else {
            return;
        };
        self.expect_end(&mut f, base, "MELDESCHLUSS");
        self.entry_deadline = Some((date, time));
    }

    pub(super) fn handle_bankverbindung(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let _bank = self.optional(&mut f, "Name der Bank");
        let _iban = self.require(&mut f, base, end, "IBAN");
        let _bic = self.optional(&mut f, "BIC");
        let _inhaber = self.require(&mut f, base, end, "Kontoinhaber");
        self.expect_end(&mut f, base, "BANKVERBINDUNG");
    }

    pub(super) fn handle_lastschrift(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let _hinweis = self.optional_value(&mut f, base, "Hinweis", parse_jn, "J or N");
        let _unterlassung = self.optional(&mut f, "Unterlassungswert");
        self.expect_end(&mut f, base, "LASTSCHRIFT");
    }

    pub(super) fn handle_besonderes(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        if let Some((_, raw)) = self.require(&mut f, base, end, "Anmerkungen") {
            self.notes = Some(text(raw));
        }
        self.expect_end(&mut f, base, "BESONDERES");
    }

    pub(super) fn handle_nachweis(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let _von =
            self.require_value(&mut f, base, end, "Nachweis von Datum", parse_date, "a date TT.MM.JJJJ");
        let _bis = self.optional_value(
            &mut f,
            base,
            "Nachweis bis Datum",
            parse_date,
            "a date TT.MM.JJJJ",
        );
        let Some((rel, raw)) = self.require(&mut f, base, end, "Bahnlänge") else {
            return;
        };
        if !in_set(raw, &[b"25", b"50", b"FW", b"AL"]) {
            self.diags.push(
                Severity::Warning,
                Self::span(base, rel, raw),
                "DSV8_INVALID_FIELD",
                format!(
                    "NACHWEIS: invalid Bahnlänge {:?}",
                    String::from_utf8_lossy(raw.trim_ascii())
                ),
            );
        }
        self.expect_end(&mut f, base, "NACHWEIS");
    }

    // ----- meet structure --------------------------------------------------

    pub(super) fn handle_abschnitt(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();

        let Some((_, _, number)) = self.require_u16(&mut f, base, end, "Abschnittsnr.") else {
            return;
        };
        let Some((_, _, date)) =
            self.require_value(&mut f, base, end, "Abschnittsdatum", parse_date, "a date TT.MM.JJJJ")
        else {
            return;
        };
        // The definitions list carries Einlass + Kampfrichtersitzung before
        // Anfangszeit; all other lists go straight to Anfangszeit.
        if matches!(self.list_type, Some(ListType::Definition)) {
            let _einlass = self.optional_value(&mut f, base, "Einlass", parse_clock, "a time HH:MM");
            let _sitzung = self.optional_value(
                &mut f,
                base,
                "Kampfrichtersitzung",
                parse_clock,
                "a time HH:MM",
            );
        }
        let Some((_, _, start)) =
            self.require_value(&mut f, base, end, "Anfangszeit", parse_clock, "a time HH:MM")
        else {
            return;
        };
        let _relative = self.optional_value(&mut f, base, "Relative Angabe", parse_jn, "J or N");
        self.expect_end(&mut f, base, "ABSCHNITT");

        if self.session_by_number.contains_key(&number) {
            self.diags.push(
                Severity::Warning,
                Span::new(base, end),
                "DSV8_DUPLICATE_SESSION",
                format!("duplicate Abschnittsnr. {number}; keeping the first"),
            );
            return;
        }
        self.session_by_number.insert(number, self.sessions.len());
        self.sessions.push(Session {
            number,
            date,
            start_time: Some(start),
            events: Vec::new(),
        });
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn handle_wettkampf(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();

        let Some((_, _, number)) = self.require_u16(&mut f, base, end, "Wettkampfnr.") else {
            return;
        };
        let Some((rel, art_raw, kind)) =
            self.require_value(&mut f, base, end, "Wettkampfart", parse_event_kind, "V/Z/F/E/A/N")
        else {
            return;
        };
        let Some((_, _, session_no)) = self.require_u16(&mut f, base, end, "Abschnittsnr.") else {
            return;
        };
        let starters = self
            .optional_value(&mut f, base, "Anzahl Starter", parse_u16, "a number")
            .map_or(1, |(_, _, v)| v);
        let Some((_, _, distance)) = self.require_u16(&mut f, base, end, "Einzelstrecke") else {
            return;
        };
        let Some((_, _, stroke)) =
            self.require_value(&mut f, base, end, "Technik", parse_stroke, "F/R/B/S/L/X")
        else {
            return;
        };
        let Some((_, _, exercise)) = self.require_value(
            &mut f,
            base,
            end,
            "Ausübung",
            parse_exercise,
            "GL/BE/AR/ST/WE/GB/KB/KR/X",
        ) else {
            return;
        };
        let Some((_, _, gender)) =
            self.require_value(&mut f, base, end, "Geschlecht", parse_gender, "M/W/D/X")
        else {
            return;
        };
        // In definitions- and result lists the next field is "Zuordnung
        // Bestenliste"; in the registration list it is the first
        // qualification field.
        let has_bestenliste = matches!(
            self.list_type,
            Some(ListType::Definition | ListType::ClubResult | ListType::MeetResult)
        );
        if has_bestenliste {
            let Some((rel, raw)) = self.require(&mut f, base, end, "Zuordnung Bestenliste") else {
                return;
            };
            if !in_set(raw, &[b"SW", b"EW", b"PA", b"MS", b"KG", b"XX"]) {
                self.diags.push(
                    Severity::Warning,
                    Self::span(base, rel, raw),
                    "DSV8_INVALID_FIELD",
                    format!(
                        "invalid Zuordnung Bestenliste {:?}",
                        String::from_utf8_lossy(raw.trim_ascii())
                    ),
                );
            }
        }
        let _qual_no =
            self.optional_value(&mut f, base, "Qualifikations-Wettkampfnr.", parse_u16, "a number");
        let _qual_art = self.optional_value(
            &mut f,
            base,
            "Qualifikations-Wettkampfart",
            parse_event_kind,
            "V/Z/F/E/A/N",
        );
        self.expect_end(&mut f, base, "WETTKAMPF");

        if distance > 25_000 {
            self.diags.push(
                Severity::Error,
                Span::new(base, end),
                "DSV8_INVALID_FIELD",
                format!("Einzelstrecke {distance} exceeds 25000 m"),
            );
            return;
        }
        if !self.session_by_number.contains_key(&session_no) {
            self.diags.push(
                Severity::Error,
                Span::new(base, end),
                "DSV8_UNKNOWN_REF",
                format!("WETTKAMPF {number}: unknown Abschnittsnr. {session_no}"),
            );
            return;
        }
        if self.event_by_key.contains_key(&(number, kind)) {
            self.diags.push(
                Severity::Warning,
                Self::span(base, rel, art_raw),
                "DSV8_DUPLICATE_EVENT",
                format!("duplicate Wettkampf {number} ({kind:?}); keeping the first"),
            );
            return;
        }
        let id = EventId(self.events.len() as u32);
        if let Some(&existing) = self.event_by_number.get(&number)
            && existing != id {
                self.diags.push(
                    Severity::Warning,
                    Self::span(base, rel, art_raw),
                    "DSV8_DUPLICATE_EVENT",
                    format!("Wettkampfnr. {number} reused for a different Wettkampfart"),
                );
            }
        self.events.push(Event {
            id,
            number,
            kind,
            distance_m: distance,
            stroke,
            exercise,
            starters,
            gender,
            heats: Vec::new(),
        });
        self.event_session.push(session_no);
        self.event_by_key.insert((number, kind), id);
        self.event_by_number.entry(number).or_insert(id);
    }

    pub(super) fn handle_wertung(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((_, _, wk)) = self.require_u16(&mut f, base, end, "Wettkampfnr.") else {
            return;
        };
        let Some((_, _, kind)) =
            self.require_value(&mut f, base, end, "Wettkampfart", parse_event_kind, "V/Z/F/E/A/N")
        else {
            return;
        };
        let Some((_, _, wid)) = self.require_u32(&mut f, base, end, "WertungsID") else {
            return;
        };
        let Some((rel, klasse_raw)) = self.require(&mut f, base, end, "Wertungsklasse Typ") else {
            return;
        };
        if !in_set(klasse_raw, &[b"JG", b"AK"]) {
            self.diags.push(
                Severity::Warning,
                Self::span(base, rel, klasse_raw),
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
        let gender = self
            .optional_value(&mut f, base, "Geschlecht", parse_gender, "M/W/D/X")
            .map(|(_, _, v)| v);
        let Some((_, name_raw)) = self.require(&mut f, base, end, "Wertungsname") else {
            return;
        };
        self.expect_end(&mut f, base, "WERTUNG");
        self.ratings.push(Rating {
            id: wid,
            event_number: wk,
            event_kind: kind,
            class_type: text(klasse_raw),
            min: text(min_raw),
            max,
            gender,
            name: text(name_raw),
        });
    }

    pub(super) fn handle_pflichtzeit(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((_, _, wk)) = self.require_u16(&mut f, base, end, "Wettkampfnr.") else {
            return;
        };
        let Some((_, _, kind)) =
            self.require_value(&mut f, base, end, "Wettkampfart", parse_event_kind, "V/Z/F/E/A/N")
        else {
            return;
        };
        let Some((_, klasse_raw)) = self.require(&mut f, base, end, "Wertungsklasse Typ") else {
            return;
        };
        let Some((_, min_raw)) = self.require(&mut f, base, end, "Mindest-Jahrgang/Altersklasse")
        else {
            return;
        };
        let max = self
            .optional_value(&mut f, base, "Maximale Jahrgang/Altersklasse", parse_jgak, "a JGAK")
            .map(|(_, _, v)| v);
        let Some((_, _, time)) =
            self.require_value(&mut f, base, end, "Pflichtzeit", parse_swim_time, "a time HH:MM:SS,hh")
        else {
            return;
        };
        let gender = self
            .optional_value(&mut f, base, "Geschlecht", parse_gender, "M/W/D/X")
            .map(|(_, _, v)| v);
        self.expect_end(&mut f, base, "PFLICHTZEIT");
        self.required_times.push(RequiredTime {
            event_number: wk,
            event_kind: kind,
            class_type: text(klasse_raw),
            min: text(min_raw),
            max,
            time,
            gender,
        });
    }

    pub(super) fn handle_meldegeld(&mut self, body: &'a [u8], base: usize) {
        const TYPES: &[&[u8]] = &[
            b"MELDEGELDPAUSCHALE",
            b"EINZELMELDEGELD",
            b"STAFFELMELDEGELD",
            b"WKMELDEGELD",
            b"MANNSCHAFTMELDEGELD",
            b"TEILNEHMERMELDEGELD",
            b"ABSCHNITTSPAUSCHALE",
        ];
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((rel, typ_raw)) = self.require(&mut f, base, end, "Meldegeld Typ") else {
            return;
        };
        let typ = typ_raw.trim_ascii();
        if !in_set(typ, TYPES) {
            self.diags.push(
                Severity::Warning,
                Self::span(base, rel, typ_raw),
                "DSV8_INVALID_FIELD",
                format!("unknown Meldegeld Typ {:?}", String::from_utf8_lossy(typ)),
            );
        }
        let Some((_, _, amount)) =
            self.require_value(&mut f, base, end, "Betrag", parse_amount_cents, "an amount like 10,00")
        else {
            return;
        };
        let wk = self
            .optional_value(&mut f, base, "Wettkampfnr.", parse_u16, "a number")
            .map(|(_, _, v)| v);
        self.expect_end(&mut f, base, "MELDEGELD");
        if typ.eq_ignore_ascii_case(b"WKMELDEGELD") && wk.is_none() {
            self.diags.push(
                Severity::Warning,
                Span::new(base, end),
                "DSV8_MISSING_FIELD",
                "WKMELDEGELD requires a Wettkampfnr.",
            );
        }
        self.fees.push(Fee {
            kind: text(typ_raw),
            amount_cents: amount,
            event_number: wk,
        });
    }
}
