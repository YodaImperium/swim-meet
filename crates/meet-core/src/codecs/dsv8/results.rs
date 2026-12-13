//! Result-list record handlers (PERSONENERGEBNIS, PNERGEBNIS, STERGEBNIS,
//! STAFFELERGEBNIS, intermediate times, reactions) and `finish` for the DSV8
//! parser. Same module tree as `dsv8.rs`.

use std::borrow::Cow;

use super::{
    parse_enm, parse_event_kind, parse_gender, parse_jgak, parse_sign, parse_swim_time, parse_u32,
    split_name, text, AthleteInput, FxMap, Parser, PendingSplit,
};
use crate::codecs::common::Fields;
use crate::codecs::ParseReport;
use crate::diagnostics::{ParseError, Severity, Span};
use crate::model::{EntryId, EntrySubject, Meet, Split, SwimTime, Course, Timing};

impl<'a> Parser<'a> {
    // ----- result records ----------------------------------------------------

    pub(super) fn handle_personenergebnis(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((rel, ext_raw, ext)) =
            self.require_u32(&mut f, base, end, "Veranstaltungs-ID des Schwimmers")
        else {
            return;
        };
        let Some((_, _, wk)) = self.require_u16(&mut f, base, end, "Wettkampf-Nr") else {
            return;
        };
        let Some((rel3, art_raw, kind)) =
            self.require_value(&mut f, base, end, "Wettkampfart", parse_event_kind, "V/Z/F/E/A/N")
        else {
            return;
        };
        let Some((_, _, wid)) = self.require_u32(&mut f, base, end, "WertungsID") else {
            return;
        };
        let Some((_, _, platz)) = self.require_u32(&mut f, base, end, "Platz") else {
            return;
        };
        let Some((_, _, endzeit)) =
            self.require_value(&mut f, base, end, "Endzeit", parse_swim_time, "a time HH:MM:SS,hh")
        else {
            return;
        };
        let grund = self.optional(&mut f, "Grund der Nichtwertung").map(|(_, r)| r);
        let bemerkung = self
            .optional(&mut f, "Disqualifikations-Bemerkung")
            .map(|(_, r)| r);
        let _erhoeht = self.optional_value(
            &mut f,
            base,
            "Erhöhtes nachträgliches Meldegeld",
            parse_enm,
            "E/F/N",
        );
        self.expect_end(&mut f, base, "PERSONENERGEBNIS");

        let Some(athlete_id) = self.athlete_by_ext(ext, Self::span(base, rel, ext_raw)) else {
            return;
        };
        let Some(event_id) = self.event_by_key(wk, kind, Self::span(base, rel3, art_raw)) else {
            return;
        };
        let entry = self.entry_for(EntrySubject::Athlete(athlete_id), event_id, SwimTime { millis: 0 });
        let status = self.status_from_grund(grund, bemerkung, Span::new(base, end));
        let final_time = (endzeit.millis > 0).then_some(endzeit);
        self.push_result(entry, wid, platz, status, final_time, Span::new(base, end));
    }

    /// PNERGEBNIS (Wettkampfergebnisliste): athlete and club are inline.
    pub(super) fn handle_pnergebnis(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((_, _, wk)) = self.require_u16(&mut f, base, end, "Wettkampfnr.") else {
            return;
        };
        let Some((rel3, art_raw, kind)) =
            self.require_value(&mut f, base, end, "Wettkampfart", parse_event_kind, "V/Z/F/E/A/N")
        else {
            return;
        };
        let Some((_, _, wid)) = self.require_u32(&mut f, base, end, "WertungsID") else {
            return;
        };
        let Some((_, _, platz)) = self.require_u32(&mut f, base, end, "Platz") else {
            return;
        };
        let grund = self.optional(&mut f, "Grund der Nichtwertung").map(|(_, r)| r);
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
        let Some((_, _, gender)) = self.require_value(
            &mut f,
            base,
            end,
            "Geschlecht des Schwimmers",
            parse_gender,
            "M/W/D/X",
        ) else {
            return;
        };
        let Some((_, _, jg)) = self.require_u16(&mut f, base, end, "Jahrgang") else {
            return;
        };
        let age_class = self
            .optional_value(&mut f, base, "Altersklasse", parse_jgak, "a JGAK")
            .map(|(_, _, v)| v);
        let Some((_, verein_raw)) = self.require(&mut f, base, end, "Verein") else {
            return;
        };
        let Some((_, _, kennzahl)) = self.require_u32(&mut f, base, end, "Vereinskennzahl") else {
            return;
        };
        let Some((_, _, endzeit)) =
            self.require_value(&mut f, base, end, "Endzeit", parse_swim_time, "a time HH:MM:SS,hh")
        else {
            return;
        };
        let bemerkung = self
            .optional(&mut f, "Disqualifikationsbemerkung")
            .map(|(_, r)| r);
        let _erhoeht = self.optional_value(
            &mut f,
            base,
            "Erhöhtes nachträgliches Meldegeld",
            parse_enm,
            "E/F/N",
        );
        let nats = self.read_nationalities(&mut f);
        self.expect_end(&mut f, base, "PNERGEBNIS");

        let club_id = self.upsert_club(kennzahl, Cow::Borrowed("0"), text(verein_raw), [0; 3], Cow::Borrowed("0"), None);
        let (first, last) = split_name(name_raw);
        let athlete_id = self.upsert_athlete(AthleteInput {
            club_id,
            dsv_id,
            ext_id: ext,
            first_name: first,
            last_name: last,
            birth_year: jg,
            age_class,
            gender,
            nationalities: nats,
            coach_id: None,
        });
        let Some(event_id) = self.event_by_key(wk, kind, Self::span(base, rel3, art_raw)) else {
            return;
        };
        let _ = (rel, ext_raw);
        let entry = self.entry_for(EntrySubject::Athlete(athlete_id), event_id, SwimTime { millis: 0 });
        let status = self.status_from_grund(grund, bemerkung, Span::new(base, end));
        let final_time = (endzeit.millis > 0).then_some(endzeit);
        self.push_result(entry, wid, platz, status, final_time, Span::new(base, end));
    }

    /// STERGEBNIS (Wettkampfergebnisliste): relay and club are inline.
    pub(super) fn handle_stergebnis(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((_, _, wk)) = self.require_u16(&mut f, base, end, "Wettkampfnr.") else {
            return;
        };
        let Some((rel3, art_raw, kind)) =
            self.require_value(&mut f, base, end, "Wettkampfart", parse_event_kind, "V/Z/F/E/A/N")
        else {
            return;
        };
        let Some((_, _, wid)) = self.require_u32(&mut f, base, end, "WertungsID") else {
            return;
        };
        let Some((_, _, platz)) = self.require_u32(&mut f, base, end, "Platz") else {
            return;
        };
        let grund = self.optional(&mut f, "Grund der Nichtwertung").map(|(_, r)| r);
        let Some((_, _, team)) = self.require_u32(&mut f, base, end, "Nummer der Mannschaft")
        else {
            return;
        };
        let Some((rel, ext_raw, ext)) =
            self.require_u32(&mut f, base, end, "Veranstaltungs-ID der Staffel")
        else {
            return;
        };
        let Some((_, verein_raw)) = self.require(&mut f, base, end, "Verein") else {
            return;
        };
        let Some((_, _, kennzahl)) = self.require_u32(&mut f, base, end, "Vereinskennzahl") else {
            return;
        };
        let Some((_, _, endzeit)) =
            self.require_value(&mut f, base, end, "Endzeit", parse_swim_time, "a time HH:MM:SS,hh")
        else {
            return;
        };
        let _dq_startnr = self.optional_value(
            &mut f,
            base,
            "Startnummer des disqualifizierten Schwimmers",
            parse_u32,
            "a number",
        );
        let bemerkung = self
            .optional(&mut f, "Disqualifikationsbemerkung")
            .map(|(_, r)| r);
        let _erhoeht = self.optional_value(
            &mut f,
            base,
            "Erhöhtes nachträgliches Meldegeld",
            parse_enm,
            "E/F/N",
        );
        self.expect_end(&mut f, base, "STERGEBNIS");

        self.upsert_club(kennzahl, Cow::Borrowed("0"), text(verein_raw), [0; 3], Cow::Borrowed("0"), None);
        let relay_id = self.upsert_relay(team, ext, Cow::Borrowed(""), Cow::Borrowed(""), None, None);
        let Some(event_id) = self.event_by_key(wk, kind, Self::span(base, rel3, art_raw)) else {
            return;
        };
        let _ = (rel, ext_raw);
        let entry = self.entry_for(EntrySubject::Relay(relay_id), event_id, SwimTime { millis: 0 });
        let status = self.status_from_grund(grund, bemerkung, Span::new(base, end));
        let final_time = (endzeit.millis > 0).then_some(endzeit);
        self.push_result(entry, wid, platz, status, final_time, Span::new(base, end));
    }

    /// STAFFELERGEBNIS (Vereinsergebnisliste): keyed by Staffel-ID.
    pub(super) fn handle_staffelergebnis(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((rel, ext_raw, ext)) =
            self.require_u32(&mut f, base, end, "Veranstaltungs-ID der Staffel")
        else {
            return;
        };
        let Some((_, _, wk)) = self.require_u16(&mut f, base, end, "Wettkampf-Nr") else {
            return;
        };
        let Some((rel3, art_raw, kind)) =
            self.require_value(&mut f, base, end, "Wettkampfart", parse_event_kind, "V/Z/F/E/A/N")
        else {
            return;
        };
        let Some((_, _, wid)) = self.require_u32(&mut f, base, end, "WertungsID") else {
            return;
        };
        let Some((_, _, platz)) = self.require_u32(&mut f, base, end, "Platz") else {
            return;
        };
        let Some((_, _, endzeit)) =
            self.require_value(&mut f, base, end, "Endzeit", parse_swim_time, "a time HH:MM:SS,hh")
        else {
            return;
        };
        let grund = self.optional(&mut f, "Grund der Nichtwertung").map(|(_, r)| r);
        let _dq_startnr = self.optional_value(
            &mut f,
            base,
            "Startnummer des disqualifizierten Schwimmers",
            parse_u32,
            "a number",
        );
        let bemerkung = self
            .optional(&mut f, "Disqualifikationsbemerkung")
            .map(|(_, r)| r);
        let _erhoeht = self.optional_value(
            &mut f,
            base,
            "Erhöhtes nachträgliches Meldegeld",
            parse_enm,
            "E/F/N",
        );
        self.expect_end(&mut f, base, "STAFFELERGEBNIS");

        let Some(relay_id) = self.relay_by_ext(ext, Self::span(base, rel, ext_raw)) else {
            return;
        };
        let Some(event_id) = self.event_by_key(wk, kind, Self::span(base, rel3, art_raw)) else {
            return;
        };
        let entry = self.entry_for(EntrySubject::Relay(relay_id), event_id, SwimTime { millis: 0 });
        let status = self.status_from_grund(grund, bemerkung, Span::new(base, end));
        let final_time = (endzeit.millis > 0).then_some(endzeit);
        self.push_result(entry, wid, platz, status, final_time, Span::new(base, end));
    }

    pub(super) fn handle_pnzwischenzeit(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((rel, ext_raw, ext)) =
            self.require_u32(&mut f, base, end, "Veranstaltungs-ID des Schwimmers")
        else {
            return;
        };
        let Some((_, _, wk)) = self.require_u16(&mut f, base, end, "Wettkampf-Nr") else {
            return;
        };
        let Some((rel3, art_raw, kind)) =
            self.require_value(&mut f, base, end, "Wettkampfart", parse_event_kind, "V/Z/F/E/A/N")
        else {
            return;
        };
        let Some((_, _, dist)) = self.require_u16(&mut f, base, end, "Distanz") else {
            return;
        };
        let Some((_, _, zeit)) =
            self.require_value(&mut f, base, end, "Zwischenzeit", parse_swim_time, "a time HH:MM:SS,hh")
        else {
            return;
        };
        self.expect_end(&mut f, base, "PNZWISCHENZEIT");

        let Some(athlete_id) = self.athlete_by_ext(ext, Self::span(base, rel, ext_raw)) else {
            return;
        };
        let Some(event_id) = self.event_by_key(wk, kind, Self::span(base, rel3, art_raw)) else {
            return;
        };
        let Some(&entry) = self.entry_by_key.get(&(EntrySubject::Athlete(athlete_id), event_id))
        else {
            self.diags.push(
                Severity::Error,
                Span::new(base, end),
                "DSV8_UNKNOWN_REF",
                format!("PNZWISCHENZEIT: no entry for swimmer {ext} in Wettkampf {wk}"),
            );
            return;
        };
        self.pending_splits.push(PendingSplit {
            entry,
            leg: 0,
            distance_m: dist,
            cumulative_millis: zeit.millis,
        });
    }

    pub(super) fn handle_stzwischenzeit(&mut self, body: &'a [u8], base: usize) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((rel, ext_raw, ext)) =
            self.require_u32(&mut f, base, end, "Veranstaltungs-ID der Staffel")
        else {
            return;
        };
        let Some((_, _, wk)) = self.require_u16(&mut f, base, end, "Wettkampf-Nr") else {
            return;
        };
        let Some((rel3, art_raw, kind)) =
            self.require_value(&mut f, base, end, "Wettkampfart", parse_event_kind, "V/Z/F/E/A/N")
        else {
            return;
        };
        let Some((_, _, leg)) = self.require_u32(
            &mut f,
            base,
            end,
            "Startnummer des Schwimmers innerhalb der Staffel",
        ) else {
            return;
        };
        let Some((_, _, dist)) = self.require_u16(&mut f, base, end, "Distanz") else {
            return;
        };
        let Some((_, _, zeit)) =
            self.require_value(&mut f, base, end, "Zwischenzeit", parse_swim_time, "a time HH:MM:SS,hh")
        else {
            return;
        };
        self.expect_end(&mut f, base, "STZWISCHENZEIT");

        let Some(relay_id) = self.relay_by_ext(ext, Self::span(base, rel, ext_raw)) else {
            return;
        };
        let Some(event_id) = self.event_by_key(wk, kind, Self::span(base, rel3, art_raw)) else {
            return;
        };
        let Some(&entry) = self.entry_by_key.get(&(EntrySubject::Relay(relay_id), event_id)) else {
            self.diags.push(
                Severity::Error,
                Span::new(base, end),
                "DSV8_UNKNOWN_REF",
                format!("STZWISCHENZEIT: no entry for Staffel {ext} in Wettkampf {wk}"),
            );
            return;
        };
        self.pending_splits.push(PendingSplit {
            entry,
            leg,
            distance_m: dist,
            cumulative_millis: zeit.millis,
        });
    }

    /// PNREAKTION / STABLOESE share the layout after the subject id:
    /// (wk, art, [leg], sign, reaction).
    pub(super) fn handle_reaction(
        &mut self,
        body: &'a [u8],
        base: usize,
        is_person: bool,
        record: &'static str,
    ) {
        let mut f = Fields::new(body);
        let end = base + body.len();
        let Some((rel, ext_raw, ext)) = self.require_u32(
            &mut f,
            base,
            end,
            if is_person {
                "Veranstaltungs-ID des Schwimmers"
            } else {
                "Veranstaltungs-ID der Staffel"
            },
        ) else {
            return;
        };
        let Some((_, _, wk)) = self.require_u16(&mut f, base, end, "Wettkampf-Nr") else {
            return;
        };
        let Some((rel3, art_raw, kind)) =
            self.require_value(&mut f, base, end, "Wettkampfart", parse_event_kind, "V/Z/F/E/A/N")
        else {
            return;
        };
        if !is_person {
            let _leg = self.require_u32(
                &mut f,
                base,
                end,
                "Startnummer des Schwimmers innerhalb der Staffel",
            );
        }
        let sign = self
            .optional_value(&mut f, base, "Art", parse_sign, "+ or -")
            .map_or(1, |(_, _, v)| v);
        let Some((_, _, reaction)) = self.require_value(
            &mut f,
            base,
            end,
            "Reaktionszeit",
            parse_swim_time,
            "a time HH:MM:SS,hh",
        ) else {
            return;
        };
        self.expect_end(&mut f, base, record);

        let subject = if is_person {
            let Some(athlete_id) = self.athlete_by_ext(ext, Self::span(base, rel, ext_raw)) else {
                return;
            };
            EntrySubject::Athlete(athlete_id)
        } else {
            let Some(relay_id) = self.relay_by_ext(ext, Self::span(base, rel, ext_raw)) else {
                return;
            };
            EntrySubject::Relay(relay_id)
        };
        let Some(event_id) = self.event_by_key(wk, kind, Self::span(base, rel3, art_raw)) else {
            return;
        };
        let Some(&entry) = self.entry_by_key.get(&(subject, event_id)) else {
            self.diags.push(
                Severity::Error,
                Span::new(base, end),
                "DSV8_UNKNOWN_REF",
                format!("{record}: no entry for Wettkampf {wk}"),
            );
            return;
        };
        self.pending_reactions
            .push((entry, sign * reaction.millis as i32));
    }

    // ----- finish ------------------------------------------------------------

    /// Resolve cross-references, attach events to sessions and splits to
    /// results, build the final `Meet`, and enforce strict mode.
    pub(super) fn finish(mut self) -> Result<ParseReport<'a>, ParseError> {
        let eof = self.input.len();
        if !self.seen_format {
            self.diags.push(
                Severity::Error,
                Span::new(eof, eof),
                "DSV8_MISSING_FORMAT",
                "FORMAT element is missing",
            );
        }
        if !self.seen_dateiende {
            self.diags.push(
                Severity::Warning,
                Span::new(eof, eof),
                "DSV8_MISSING_DATEIENDE",
                "DATEIENDE element is missing",
            );
        }
        if self.strict && self.diags.has_errors() {
            return Err(ParseError {
                diagnostics: self.diags.into_vec(),
            });
        }
        let diagnostics = self.diags.into_vec();

        // Attach events to their session.
        let mut events = std::mem::take(&mut self.events);
        let event_session = std::mem::take(&mut self.event_session);
        for (event, session_no) in events.drain(..).zip(event_session) {
            if let Some(&idx) = self.session_by_number.get(&session_no) {
                self.sessions[idx].events.push(event);
            }
        }

        // Group pending splits by (entry, leg), sort by distance, compute
        // lap times, and attach them to every result of the entry.
        let mut grouped: FxMap<(EntryId, u32), Vec<(u16, u32)>> = FxMap::default();
        for p in &self.pending_splits {
            grouped
                .entry((p.entry, p.leg))
                .or_default()
                .push((p.distance_m, p.cumulative_millis));
        }
        let mut splits_by_entry: FxMap<EntryId, Vec<Split>> = FxMap::default();
        for ((entry, leg), mut v) in grouped {
            v.sort_by_key(|&(dist, _)| dist);
            let mut prev = 0u32;
            for (dist, cum) in v {
                let split = cum.saturating_sub(prev);
                prev = cum;
                splits_by_entry.entry(entry).or_default().push(Split {
                    distance_m: dist,
                    cumulative_time: SwimTime { millis: cum },
                    split_time: SwimTime { millis: split },
                    leg,
                });
            }
        }
        // Deterministic order: by leg, then distance.
        for splits in splits_by_entry.values_mut() {
            splits.sort_by_key(|s| (s.leg, s.distance_m));
        }
        for result in &mut self.results {
            if let Some(splits) = splits_by_entry.get(&result.entry_id) {
                result.splits = splits.clone();
            }
        }

        // Attach reaction times.
        let reactions: FxMap<EntryId, i32> = self.pending_reactions.into_iter().collect();
        for result in &mut self.results {
            if let Some(&reaction) = reactions.get(&result.entry_id) {
                result.reaction = Some(reaction);
            }
        }

        let meet: Meet<'a> = Meet {
            name: self.name,
            location: self.location,
            course: self.course.unwrap_or(Course::Short25m),
            timing: self.timing.unwrap_or(Timing::MANUAL),
            organizer: self.organizer,
            host: self.host,
            venue: self.venue,
            contact: self.contact,
            entry_deadline: self.entry_deadline,
            notes: self.notes,
            fees: self.fees,
            ratings: self.ratings,
            required_times: self.required_times,
            clubs: self.clubs,
            athletes: self.athletes,
            coaches: self.coaches,
            officials: self.officials,
            relays: self.relays,
            judges: self.judges,
            sessions: self.sessions,
            entries: self.entries,
            results: self.results,
        };
        Ok(ParseReport { meet, diagnostics })
    }
}
