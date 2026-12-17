//! Tests for the DSV8 codec: byte-level helpers, the shipped format-7
//! fixture, the four list-type examples from the spec, and error handling.

use std::borrow::Cow;

use chrono::{NaiveDate, NaiveTime};

use super::super::common::{
    decode_input, parse_amount_cents, parse_clock, parse_date, swim_time_to_millis, Record,
};
use super::super::{Codec, ParseOptions, SourceEncoding};
use super::Dsv8;
use crate::diagnostics::Severity;
use crate::model::{Course, EntrySubject, EventKind, Gender, ResultStatus, Stroke, Timing};

const FIXTURE: &[u8] = include_bytes!("../../../fixtures/2025-01-04-Meppen-SVHaren-Me.dsv7");

fn parse(input: &[u8]) -> crate::codecs::ParseReport<'_> {
    Dsv8.parse(input, &ParseOptions::default())
        .expect("lenient parse should succeed")
}

fn parse_strict(input: &[u8]) -> Result<crate::codecs::ParseReport<'_>, crate::diagnostics::ParseError> {
    Dsv8.parse(
        input,
        &ParseOptions {
            strict: true,
            ..Default::default()
        },
    )
}

fn error_codes(report: &crate::codecs::ParseReport<'_>) -> Vec<&'static str> {
    report
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.code)
        .collect()
}

// ----- byte-level helpers ---------------------------------------------------

#[test]
fn swim_time_parsing() {
    assert_eq!(swim_time_to_millis(b"00:01:44,89"), Some(104_890));
    assert_eq!(swim_time_to_millis(b"1:44,89"), Some(104_890));
    assert_eq!(swim_time_to_millis(b"44,89"), Some(44_890));
    assert_eq!(swim_time_to_millis(b"00:00:00,00"), Some(0));
    assert_eq!(swim_time_to_millis(b"1:02:03,04"), Some(3_723_040));
    assert_eq!(swim_time_to_millis(b" 00:00:29,03 "), Some(29_030));
    assert_eq!(swim_time_to_millis(b""), None);
    assert_eq!(swim_time_to_millis(b"abc"), None);
    assert_eq!(swim_time_to_millis(b"12,3"), None); // hundredths must be 2 digits
    assert_eq!(swim_time_to_millis(b"1:2:3:4,00"), None); // max 3 groups
    assert_eq!(swim_time_to_millis(b"1:44.89"), None); // decimal comma only
}

#[test]
fn date_clock_amount_parsing() {
    assert_eq!(
        parse_date(b"04.01.2025"),
        NaiveDate::from_ymd_opt(2025, 1, 4)
    );
    assert_eq!(parse_date(b"1.1.2025"), NaiveDate::from_ymd_opt(2025, 1, 1));
    assert_eq!(parse_date(b"32.01.2025"), None);
    assert_eq!(parse_date(b"04.01.2025."), None);
    assert_eq!(
        parse_clock(b"09:48"),
        NaiveTime::from_hms_opt(9, 48, 0)
    );
    assert_eq!(parse_clock(b"25:00"), None);
    assert_eq!(parse_amount_cents(b"10,00"), Some(1_000));
    assert_eq!(parse_amount_cents(b"0,50"), Some(50));
    assert_eq!(parse_amount_cents(b"10.00"), None);
    assert_eq!(parse_amount_cents(b"10,0"), None);
}

#[test]
fn decode_input_is_zero_copy_for_utf8() {
    let input = b"FORMAT:Vereinsmeldeliste;8;\nDATEIENDE\n";
    assert!(matches!(
        decode_input(input, SourceEncoding::Auto),
        Cow::Borrowed(_)
    ));
    // BOM is stripped.
    let with_bom = b"\xEF\xBB\xBFabc";
    assert!(matches!(
        decode_input(with_bom, SourceEncoding::Auto),
        Cow::Borrowed("abc")
    ));
    // Invalid UTF-8 falls back to Windows-1252: 0xF6 is 'ö' there.
    assert_eq!(decode_input(&[0xF6], SourceEncoding::Auto).as_ref(), "ö");
}

#[test]
fn record_split_works() {
    let (rt, fields) = Record::new(b"WETTKAMPF:1;V;").split().unwrap();
    assert_eq!(rt, b"WETTKAMPF");
    let collected: Vec<&[u8]> = fields.map(|(_, f)| f).collect();
    assert_eq!(collected, vec![b"1".as_slice(), b"V".as_slice(), b"".as_slice()]);
    // ':' inside the body (times) is data, not a separator:
    let (rt, fields) = Record::new(b"STARTPN:685;4;00:01:44,89;").split().unwrap();
    assert_eq!(rt, b"STARTPN");
    let collected: Vec<&[u8]> = fields.map(|(_, f)| f).collect();
    assert_eq!(
        collected,
        vec![b"685".as_slice(), b"4".as_slice(), b"00:01:44,89".as_slice(), b"".as_slice()]
    );
    // field offsets are line-relative:
    let (_rt, fields) = Record::new(b"AB: x ;y;").split().unwrap();
    let offs: Vec<usize> = fields.map(|(o, _)| o).collect();
    assert_eq!(offs, vec![3, 7, 9]);
    assert!(Record::new(b"DATEIENDE").split().is_none());
    assert!(Record::new(b"a;b:c").split().is_none()); // ';' before ':' → not a record
}

#[test]
fn fields_iterator_line_relative_offsets() {
    let (_rt, f) = Record::new(b"X:a;b").split().unwrap();
    let _ = f;
    let items: Vec<(usize, &[u8])> = Record::new(b"X:a;b").split().unwrap().1.collect();
    assert_eq!(items, vec![(2, b"a".as_slice()), (4, b"b".as_slice())]);
}

// ----- the shipped fixture (a real format-7 Vereinsmeldeliste) ---------------

#[test]
fn parses_shipped_fixture_without_errors() {
    let report = parse(FIXTURE);
    assert_eq!(error_codes(&report), Vec::<&'static str>::new());

    let meet = &report.meet;
    assert_eq!(meet.name, "33. Internationales Neujahrsschwimmen");
    assert_eq!(meet.location, "Meppen");
    assert_eq!(meet.course, Course::Short25m);
    assert_eq!(meet.timing, Timing::AUTOMATIC);

    assert_eq!(meet.sessions.len(), 2);
    assert_eq!(meet.sessions[0].number, 1);
    assert_eq!(meet.sessions[0].date, NaiveDate::from_ymd_opt(2025, 1, 4).unwrap());
    assert_eq!(meet.sessions[0].start_time, NaiveTime::from_hms_opt(9, 0, 0));
    let total_events: usize = meet.sessions.iter().map(|s| s.events.len()).sum();
    assert_eq!(total_events, 29);
    assert_eq!(meet.sessions[0].events[0].number, 1);
    assert_eq!(meet.sessions[0].events[0].kind, EventKind::Decision);
    assert_eq!(meet.sessions[0].events[0].distance_m, 100);
    assert_eq!(meet.sessions[0].events[0].stroke, Stroke::IM);
    assert_eq!(meet.sessions[0].events[0].starters, 4);
    assert_eq!(meet.sessions[0].events[0].gender, Gender::Male);

    assert_eq!(meet.clubs.len(), 1);
    let club = &meet.clubs[0];
    assert_eq!(club.code, "3867");
    assert_eq!(club.name, "SV Haren");
    assert_eq!(&club.nation, b"GER");
    assert_eq!(club.parent, "9");

    assert_eq!(meet.athletes.len(), 25);
    let albers = meet.athletes.iter().find(|a| a.start_no == 685).unwrap();
    assert_eq!(albers.last_name, "Albers");
    assert_eq!(albers.first_name, "Mats");
    assert_eq!(albers.dsv_id, 849_644);
    assert_eq!(albers.birth_year, 2017);
    assert_eq!(albers.gender, Gender::Female);
    assert_eq!(albers.nationalities, [Some(*b"GER"), None, None]);
    assert_eq!(albers.club_id, club.id);
    // UTF-8 name survives decoding.
    assert!(meet.athletes.iter().any(|a| a.last_name == "Möller"));

    // 99 STARTPN + 2 STARTST.
    assert_eq!(meet.entries.len(), 101);
    let entry = meet
        .entries
        .iter()
        .find(|e| matches!(e.subject, EntrySubject::Athlete(id) if id == albers.id))
        .unwrap();
    assert_eq!(entry.seed_time.millis, 0); // 00:00:00,00 sentinel
    let seeded = meet.entries.iter().find(|e| e.seed_time.millis == 104_890).unwrap();
    assert!(seeded.seed_time.millis > 0);

    assert_eq!(meet.relays.len(), 2);
    let relay = meet.relays.iter().find(|r| r.external_id == 340).unwrap();
    assert_eq!(relay.team_number, 1);
    assert_eq!(relay.rating_class, "JG");
    assert_eq!(relay.min_age, "2004");
    assert_eq!(relay.members.len(), 4);
    assert_eq!(relay.members[0].position, 1);

    assert_eq!(meet.coaches.len(), 1);
    assert_eq!(meet.coaches[0].last_name, "Stein");
    assert_eq!(meet.coaches[0].gender, None); // format 7 has no gender field
    assert_eq!(meet.officials.len(), 4);
    assert_eq!(meet.officials[0].group, "WKR");
    assert_eq!(
        meet.officials.iter().map(|o| o.assignments.len()).sum::<usize>(),
        4
    );

    let contact = meet.contact.as_ref().unwrap();
    assert_eq!(contact.name, "Dietrich, Tom");
    assert_eq!(contact.email.as_deref(), Some("carla.herrmann@example.org"));

    // Version 7 is reported as info, not an error.
    assert!(report
        .diagnostics
        .iter()
        .any(|d| d.code == "DSV8_VERSION_MISMATCH" && d.severity == Severity::Info));

    // Strict mode still succeeds: no error-severity diagnostics.
    assert!(parse_strict(FIXTURE).is_ok());
}

// ----- the four spec examples -------------------------------------------------

const DEFLIST: &str = "\
FORMAT:Wettkampfdefinitionsliste;8;
ERZEUGER:Schwimmsoftware;1.01;info@meinewebseite.de;
VERANSTALTUNG:EDV-Testwettkampf des SV NRW;Duisburg;50;HANDZEIT;
VERANSTALTUNGSORT:Schwimmstadion Duisburg-Wedau;Margaretenstr. 11;47055;Duisburg;GER;09999/11111;Kein Fax;;
AUSSCHREIBUNGIMNETZ:http://www.GibtsNicht.de;
VERANSTALTER:Schwimmverband NRW;
AUSRICHTER:SC Duisburg;Biene, Petra;Wabenstr. 69;47055;Duisburg;GER;0888/22222;0888/22223;PetraBiene@GibtsNicht.de;
MELDEADRESSE:Biene, Petra;Wabenstr. 69;47055;Duisburg;GER;0888/22222;0888/22223;PetraBiene@GibtsNicht.de;
MELDESCHLUSS:01.03.2002;18:00;
BESONDERES:Bitte Ausschreibung beachten!;
ABSCHNITT:1;09.03.2002;15:00;15:15;16:00;;
ABSCHNITT:2;10.03.2002;15:00;15:15;16:00;;
WETTKAMPF:1;V;1;;100;F;GL;W;SW;;;
WETTKAMPF:2;V;1;;50;R;GL;M;SW;;;
WETTKAMPF:3;E;2;;200;S;GL;W;SW;;;
WETTKAMPF:4;E;2;4;100;B;GL;M;SW;;;
WETTKAMPF:5;E;1;;100;F;GL;W;SW;;;
WETTKAMPF:101;F;1;;100;F;GL;W;SW;1;V;
WERTUNG:1;V;1;JG;0;9999;;OFFENE WERTUNG;
WERTUNG:1;V;2;JG;1989;;;JAHRGANG 1989;
WERTUNG:1;V;3;JG;1990;;;JAHRGANG 1990;
WERTUNG:2;V;4;JG;0;9999;;OFFENE WERTUNG;
WERTUNG:3;E;5;JG;0;9999;;OFFENE WERTUNG;
WERTUNG:4;E;6;JG;0;9999;;OFFENE WERTUNG;
WERTUNG:5;F;8;JG;0;9999;;OFFENE WERTUNG;
PFLICHTZEIT:1;V;JG;0;1990;00:00:55,00;;
PFLICHTZEIT:1;V;JG;1991;9999;00:00:56,00;;
MELDEGELD:MELDEGELDPAUSCHALE;10,00;;
MELDEGELD:EINZELMELDEGELD;2,50;;
MELDEGELD:STAFFELMELDEGELD;5,00;;
MELDEGELD:WKMELDEGELD;6,00;3;
DATEIENDE
";

const MELDELIST: &str = "\
FORMAT:Vereinsmeldeliste;8;
ERZEUGER:Schwimmsoftware;1.01;info@meinewebseite.de;
VERANSTALTUNG:EDV-Testwettkampf des SV NRW;Duisburg;50;HANDZEIT;
ABSCHNITT:1;09.03.2002;16:00;;
ABSCHNITT:2;10.03.2002;16:00;;
WETTKAMPF:1;V;1;;100;F;GL;W;;;
WETTKAMPF:2;V;1;;50;R;GL;M;;;
WETTKAMPF:3;E;2;;200;S;GL;W;;;
WETTKAMPF:4;E;2;4;100;B;GL;M;;;
WETTKAMPF:5;E;1;;100;F;GL;W;;;
WETTKAMPF:101;F;1;;100;F;GL;W;1;V;
VEREIN:SV Hansa Adorf;1234;17;GER;N;
ANSPRECHPARTNER:Mücke, Heinz;Kastenstr.69;12345;Adorf;GER;09999/11111;Kein Fax;HeinzMuecke@GibtsNicht.de;
KARIMELDUNG:1;Mücke, Gerda;WKR;W;
KARIABSCHNITT:1;1;;
KARIABSCHNITT:1;2;;
KARIMELDUNG:2;Mücke, Heinz;AUS;M;
KARIABSCHNITT:2;1;;
KARIABSCHNITT:2;2;AUS;
TRAINER:1;Meyer, Paul;M;
PNMELDUNG:Keller, Simone;123456;4711;W;1990;;1;GER;;;
STARTPN:4711;1;00:01:01,02;
STARTPN:4711;3;00:02:38,10;
PNMELDUNG:Schumann, Sandra;123457;4712;W;1990;;;GER;;;
STARTPN:4712;1;00:01:03,30;
STARTPN:4712;3;00:02:42,52;
PNMELDUNG:Lustig, Peter;123450;4713;M;1989;;;GER;;;
PNMELDUNG:Reimer, Ralf;123451;4714;M;1989;;;GER;;;
PNMELDUNG:Buchen, Thomas;123452;4715;M;1990;;;GER;;;
PNMELDUNG:Schlimm, Ralf;123453;4716;M;1989;;;GER;;;
STMELDUNG:1;2525;JG;1989;1990;;
STARTST:2525;4;00:04:30,04;
STAFFELPERSON:2525;4;4713;1;
STAFFELPERSON:2525;4;4714;2;
STAFFELPERSON:2525;4;4715;3;
STAFFELPERSON:2525;4;4716;4;
DATEIENDE
";

const CLUB_RESULT: &str = "\
FORMAT:VEREINSERGEBNISLISTE;8;
ERZEUGER:Schwimmsoftware;1.01;info@meinewebseite.de;
VERANSTALTUNG:EDV-Testwettkampf des SV NRW;Duisburg;25;HANDZEIT;
VERANSTALTER:Schwimmverband NRW;
AUSRICHTER:SC Duisburg;Biene, Petra;Wabenstr. 69;47055;Duisburg;GER;0888/22222;0888/22223;PetraBiene@GibtsNicht.de;
ABSCHNITT:1;09.03.2002;16:00;;
ABSCHNITT:2;10.03.2002;16:00;;
KAMPFGERICHT:1;SPR;Heinze, Wolfgang; SV Hansa Adorf;
WETTKAMPF:1;V;1;;100;F;GL;W;SW;;;
WETTKAMPF:2;V;1;;50;R;GL;M;SW;;;
WETTKAMPF:3;E;2;;200;S;GL;W;SW;;;
WETTKAMPF:4;E;2;4;100;B;GL;M;SW;;;
WETTKAMPF:5;E;1;;100;F;GL;W;SW;;;
WETTKAMPF:101;F;1;;100;F;GL;W;SW;1;V;
WERTUNG:1;V;1;JG;0;9999;;OFFENE WERTUNG;
WERTUNG:1;V;2;JG;1989;;;JAHRGANG 1989;
WERTUNG:1;V;3;JG;1990;;;JAHRGANG 1990;
WERTUNG:2;V;4;JG;0;9999;;OFFENE WERTUNG;
WERTUNG:3;E;5;JG;0;9999;;OFFENE WERTUNG;
WERTUNG:4;E;6;JG;0;9999;;OFFENE WERTUNG;
WERTUNG:5;F;7;JG;0;9999;;OFFENE WERTUNG;
VEREIN:SV Hansa Adorf;1234;17;GER;
PERSON:Keller, Simone;123456;4711;W;1990;;GER;;;
PERSONENERGEBNIS:4711;1;V;1;8;00:01:00,82;;;;
PERSONENERGEBNIS:4711;1;V;3;1;00:01:00,82;;;;
PNZWISCHENZEIT:4711;1;V;50;00:00:29,03;
STAFFEL:1;2525;JG;1989;1990;
STAFFELPERSON:2525;4;E;Lustig, Peter;123450;1;M;1989;;GER;;;
STAFFELPERSON:2525;4;E;Reimer, Ralf;123451;2;M;1989;;GER;;;
STAFFELPERSON:2525;4;E;Buchen, Thomas;123452;3;M;1990;;GER;;;
STAFFELPERSON:2525;4;E;Schlimm, Ralf;123453;4;M;1989;;GER;;;
STAFFELERGEBNIS:2525;4;E;4;2;00:04:30,84;;;;;
STZWISCHENZEIT:2525;4;E;1;100;00:01:03,61;
STZWISCHENZEIT:2525;4;E;2;200;00:02:10,02;
STZWISCHENZEIT:2525;4;E;3;300;00:03:22,83;
STZWISCHENZEIT:2525;4;E;4;400;00:04:30,84;
DATEIENDE
";

const MEET_RESULT: &str = "\
FORMAT:WETTKAMPFERGEBNISLISTE;8;
ERZEUGER:Schwimmsoftware;1.01;info@meinewebseite.de;
VERANSTALTUNG:EDV-Testwettkampf des SV NRW;Duisburg;25;HANDZEIT;
VERANSTALTER:Schwimmverband NRW;
AUSRICHTER:SC Duisburg;Biene, Petra;Wabenstr. 69;47055;Duisburg;GER;0888/22222;0888/22223;PetraBiene@GibtsNicht.de;
ABSCHNITT:1;09.03.2002;16:00;;
ABSCHNITT:2;10.03.2002;16:00;;
KAMPFGERICHT:1;SPR;Heinze, Wolfgang; SV Hansa Adorf;
WETTKAMPF:1;V;1;;100;F;GL;W;SW;;;
WETTKAMPF:2;V;1;;50;R;GL;M;SW;;;
WETTKAMPF:3;E;2;;200;S;GL;W;SW;;;
WETTKAMPF:4;E;2;4;100;B;GL;M;SW;;;
WETTKAMPF:5;E;1;;100;F;GL;W;SW;;;
WETTKAMPF:101;F;1;;100;F;GL;W;SW;1;V;
WERTUNG:1;V;1;JG;0;9999;;OFFENE WERTUNG;
WERTUNG:1;V;2;JG;1989;;;JAHRGANG 1989;
WERTUNG:1;V;3;JG;1990;;;JAHRGANG 1990;
WERTUNG:2;V;4;JG;0;9999;;OFFENE WERTUNG;
WERTUNG:3;E;5;JG;0;9999;;OFFENE WERTUNG;
WERTUNG:4;E;6;JG;0;9999;;OFFENE WERTUNG;
WERTUNG:5;F;8;JG;0;9999;;OFFENE WERTUNG;
VEREIN:SV Hansa Adorf;1234;17;GER;
VEREIN:Delphin Burgstadt;1235;10;GER;
VEREIN:SC Wfr. Cleve;1236;10;GER;
VEREIN:SC Duisburg;1237;10;GER;
VEREIN:SG Essen-Nord;1238;10;GER;
PNERGEBNIS:1;V;1;8;;Keller, Simone;123456;4711;W;1990;;SV Hansa Adorf;1234;00:01:00,82;;;GER;;;
PNERGEBNIS:1;V;3;1;;Keller, Simone;123456;4711;W;1990;;SV Hansa Adorf;1234;00:01:00,82;;;GER;;;
PNZWISCHENZEIT:4711;1;V;50;00:00:29,06;
PNERGEBNIS:1;V;1;9;;Evers, Claudia;123459;5001;W;1990;;SC Duisburg;1237;00:01:00,93;;;GER;;;
PNERGEBNIS:1;V;3;2;;Evers, Claudia;123459;5001;W;1990;;SC Duisburg;1237;00:01:00,93;;;GER;;;
PNZWISCHENZEIT:5001;1;V;50;00:00:29,07;
PNERGEBNIS:1;V;1;8;;Post, Nicola;123440;5002;W;1990;;SG Essen-Nord;1238;00:01:01,44;;;GER;;;
PNERGEBNIS:1;V;3;5;;Post, Nicola;123440;5002;W;1990;;SG Essen-Nord;1238;00:01:01,44;;;GER;;;
PNZWISCHENZEIT:5002;1;V;50;00:00:30,00;
STERGEBNIS:4;E;6;1;;1;2012;Delphin Burgstadt;1235;00:04:29,74;;;;
STAFFELPERSON:2012;4;E;Lücke, Volker;123437;1;M;1989;;GER;;;
STAFFELPERSON:2012;4;E;Heider, Oliver;123435;2;M;1990;;GER;;;
STAFFELPERSON:2012;4;E;Berger, Thomas;123438;3;M;1990;;GER;;;
STAFFELPERSON:2012;4;E;Schön, Holger;123439;4;M;1989;;GER;;;
STZWISCHENZEIT:2012;4;E;1;100;00:01:04,11;
STZWISCHENZEIT:2012;4;E;2;200;00:02:10,82;
STZWISCHENZEIT:2012;4;E;3;300;00:03:20,73;
STZWISCHENZEIT:2012;4;E;4;400;00:04:29,74;
DATEIENDE
";

#[test]
fn spec_example_wettkampfdefinitionsliste() {
    let report = parse(DEFLIST.as_bytes());
    assert_eq!(error_codes(&report), Vec::<&'static str>::new());
    let meet = &report.meet;
    assert_eq!(meet.name, "EDV-Testwettkampf des SV NRW");
    assert_eq!(meet.location, "Duisburg");
    assert_eq!(meet.course, Course::M50);
    assert_eq!(meet.timing, Timing::MANUAL);
    assert_eq!(meet.organizer, "Schwimmverband NRW");
    assert_eq!(meet.host, "SC Duisburg");
    assert_eq!(meet.venue.as_ref().unwrap().name, "Schwimmstadion Duisburg-Wedau");
    assert_eq!(meet.contact.as_ref().unwrap().name, "Biene, Petra");
    assert_eq!(
        meet.entry_deadline,
        Some((
            NaiveDate::from_ymd_opt(2002, 3, 1).unwrap(),
            NaiveTime::from_hms_opt(18, 0, 0).unwrap()
        ))
    );
    assert!(meet.notes.is_some());
    assert_eq!(meet.sessions.len(), 2);
    assert_eq!(meet.sessions[0].events.len(), 4);
    assert_eq!(meet.sessions[1].events.len(), 2);
    let wk101 = meet.sessions[0]
        .events
        .iter()
        .find(|e| e.number == 101)
        .unwrap();
    assert_eq!(wk101.kind, EventKind::Final);
    assert_eq!(meet.ratings.len(), 7);
    assert_eq!(meet.required_times.len(), 2);
    assert_eq!(meet.required_times[0].time.millis, 55_000);
    assert_eq!(meet.fees.len(), 4);
    let wk_fee = meet.fees.iter().find(|f| f.kind == "WKMELDEGELD").unwrap();
    assert_eq!(wk_fee.amount_cents, 600);
    assert_eq!(wk_fee.event_number, Some(3));
    assert_eq!(meet.clubs.len(), 0);
    assert_eq!(meet.entries.len(), 0);
}

#[test]
fn spec_example_vereinsmeldeliste() {
    let report = parse(MELDELIST.as_bytes());
    assert_eq!(error_codes(&report), Vec::<&'static str>::new());
    let meet = &report.meet;
    assert_eq!(meet.clubs.len(), 1);
    assert_eq!(meet.clubs[0].billing.as_deref(), Some("N"));
    assert_eq!(meet.athletes.len(), 6);
    let keller = meet.athletes.iter().find(|a| a.start_no == 4711).unwrap();
    assert_eq!(keller.last_name, "Keller");
    assert_eq!(keller.first_name, "Simone");
    assert_eq!(keller.coach_id, Some(meet.coaches[0].coach_id));
    // 4 STARTPN + 1 STARTST.
    assert_eq!(meet.entries.len(), 5);
    let starters: Vec<_> = meet
        .entries
        .iter()
        .filter(|e| matches!(e.subject, EntrySubject::Athlete(id) if id == keller.id))
        .collect();
    assert_eq!(starters.len(), 2);
    assert_eq!(starters[0].seed_time.millis, 61_020); // 00:01:01,02
    assert_eq!(starters[1].seed_time.millis, 158_100); // 00:02:38,10
    assert_eq!(meet.relays.len(), 1);
    assert_eq!(meet.relays[0].members.len(), 4);
    assert!(meet
        .entries
        .iter()
        .any(|e| matches!(e.subject, EntrySubject::Relay(r) if r == meet.relays[0].id)));
    assert_eq!(meet.officials.len(), 2);
    assert_eq!(meet.officials[0].gender, Some(Gender::Female));
    assert_eq!(meet.officials[0].assignments.len(), 2);
    assert_eq!(meet.officials[1].assignments.len(), 2);
    assert_eq!(meet.officials[1].assignments[1].wish.as_deref(), Some("AUS"));
    assert_eq!(meet.coaches.len(), 1);
    assert_eq!(meet.contact.as_ref().unwrap().name, "Mücke, Heinz");
}

#[test]
fn spec_example_vereinsergebnisliste() {
    let report = parse(CLUB_RESULT.as_bytes());
    assert_eq!(error_codes(&report), Vec::<&'static str>::new());
    let meet = &report.meet;
    assert_eq!(meet.athletes.len(), 1);
    assert_eq!(meet.results.len(), 3); // 2 PERSONENERGEBNIS + 1 STAFFELERGEBNIS
    let keller_results: Vec<_> = meet
        .results
        .iter()
        .filter(|r| r.rating_id == 1 || r.rating_id == 3)
        .collect();
    assert_eq!(keller_results.len(), 2);
    assert!(keller_results
        .iter()
        .all(|r| r.final_time.is_some() && r.final_time.unwrap().millis == 60_820));
    // The 50 m split is attached to both results of the entry.
    assert!(keller_results.iter().all(|r| r.splits.len() == 1));
    assert_eq!(keller_results[0].splits[0].distance_m, 50);
    assert_eq!(keller_results[0].splits[0].cumulative_time.millis, 29_030);
    assert_eq!(keller_results[0].splits[0].split_time.millis, 29_030);
    assert!(matches!(keller_results[0].status, ResultStatus::Official));
    let relay_result = meet.results.iter().find(|r| r.rating_id == 4).unwrap();
    assert_eq!(relay_result.place, 2);
    assert_eq!(relay_result.splits.len(), 4);
    // One split per leg (100..400 m), ordered by leg.
    assert_eq!(relay_result.splits[0].leg, 1);
    assert_eq!(relay_result.splits[3].leg, 4);
    assert_eq!(relay_result.splits[0].cumulative_time.millis, 63_610);
    assert_eq!(relay_result.splits[3].cumulative_time.millis, 270_840);
    assert_eq!(relay_result.splits[3].distance_m, 400);
    assert_eq!(meet.judges.len(), 1);
    assert_eq!(meet.judges[0].position, "SPR");
    assert_eq!(meet.relays.len(), 1);
    assert_eq!(meet.relays[0].members.len(), 4);
}

#[test]
fn spec_example_wettkampfergebnisliste() {
    let report = parse(MEET_RESULT.as_bytes());
    assert_eq!(error_codes(&report), Vec::<&'static str>::new());
    let meet = &report.meet;
    assert_eq!(meet.clubs.len(), 5);
    // Athletes are created from inline PNERGEBNIS data.
    assert_eq!(meet.athletes.len(), 3);
    let keller = meet.athletes.iter().find(|a| a.start_no == 4711).unwrap();
    assert_eq!(keller.dsv_id, 123_456);
    assert_eq!(keller.club_id, meet.clubs[0].id); // SV Hansa Adorf, 1234
    assert_eq!(meet.entries.len(), 4); // 3 athletes + 1 relay
    assert_eq!(meet.results.len(), 7); // 6 PNERGEBNIS + 1 STERGEBNIS
    let relay = &meet.relays[0];
    assert_eq!(relay.external_id, 2012);
    assert_eq!(relay.team_number, 1);
    assert_eq!(relay.members.len(), 4);
    let relay_result = meet.results.iter().find(|r| r.rating_id == 6).unwrap();
    assert_eq!(relay_result.final_time.unwrap().millis, 269_740);
    assert_eq!(relay_result.splits.len(), 4);
    assert_eq!(relay_result.splits[0].leg, 1);
    // Splits of Keller's entry.
    let keller_result = meet
        .results
        .iter()
        .find(|r| r.rating_id == 1)
        .unwrap();
    assert_eq!(keller_result.splits[0].cumulative_time.millis, 29_060);
}

// ----- diagnostics / robustness ------------------------------------------------

#[test]
fn format_must_be_first() {
    let input = b"VEREIN:SV X;1234;1;GER;\nDATEIENDE\n";
    let report = parse(input);
    let codes = error_codes(&report);
    assert!(codes.contains(&"DSV8_FORMAT_NOT_FIRST"));
    assert!(codes.contains(&"DSV8_MISSING_FORMAT"));
    assert!(parse_strict(input).is_err());
}

#[test]
fn unknown_record_is_a_warning() {
    let input = b"FORMAT:Vereinsmeldeliste;8;\nFOOBAR:1;2;\nDATEIENDE\n";
    let report = parse(input);
    assert_eq!(error_codes(&report), Vec::<&'static str>::new());
    assert!(report
        .diagnostics
        .iter()
        .any(|d| d.code == "DSV8_UNKNOWN_RECORD" && d.severity == Severity::Warning));
}

#[test]
fn record_not_in_list_type_is_a_warning() {
    // PNERGEBNIS does not belong to a Vereinsmeldeliste.
    let input = b"FORMAT:Vereinsmeldeliste;8;\nPNERGEBNIS:1;V;1;1;;A, B;1;1;W;1990;;V;1;00:01:00,00;;;;\nDATEIENDE\n";
    let report = parse(input);
    assert!(report
        .diagnostics
        .iter()
        .any(|d| d.code == "DSV8_UNEXPECTED_RECORD"));
}

#[test]
fn invalid_time_is_an_error_and_strict_aborts() {
    let input = b"\
FORMAT:Vereinsmeldeliste;8;
ABSCHNITT:1;01.01.2025;10:00;N;
WETTKAMPF:1;E;1;;100;F;GL;M;;;
VEREIN:SV X;1234;1;GER;N;
PNMELDUNG:Muster, Max;111111;1;M;2000;;;GER;;;
STARTPN:1;1;nicht-zeit;
DATEIENDE
";
    let report = parse(input);
    assert!(error_codes(&report).contains(&"DSV8_INVALID_FIELD"));
    let err = parse_strict(input).unwrap_err();
    assert!(err.diagnostics.iter().any(|d| d.code == "DSV8_INVALID_FIELD"));
}

#[test]
fn unknown_references_are_errors() {
    let input = b"\
FORMAT:Vereinsmeldeliste;8;
ABSCHNITT:1;01.01.2025;10:00;N;
WETTKAMPF:1;E;1;;100;F;GL;M;;;
VEREIN:SV X;1234;1;GER;N;
STARTPN:999;1;00:01:00,00;
STARTPN:1;77;00:01:00,00;
DATEIENDE
";
    // 999 = unknown swimmer; swimmer 1 does not exist either (no PNMELDUNG).
    let report = parse(input);
    let codes = error_codes(&report);
    assert_eq!(codes.iter().filter(|&&c| c == "DSV8_UNKNOWN_REF").count(), 2);
    assert!(parse_strict(input).is_err());
}

#[test]
fn dateiende_rules() {
    // Missing DATEIENDE -> warning.
    let report = parse(b"FORMAT:Vereinsmeldeliste;8;\n");
    assert!(report
        .diagnostics
        .iter()
        .any(|d| d.code == "DSV8_MISSING_DATEIENDE"));
    // Content after DATEIENDE -> warning, record ignored.
    let report = parse(b"FORMAT:Vereinsmeldeliste;8;\nDATEIENDE\nABSCHNITT:1;01.01.2025;10:00;N;\n");
    assert!(report
        .diagnostics
        .iter()
        .any(|d| d.code == "DSV8_CONTENT_AFTER_DATEIENDE"));
    assert!(report.meet.sessions.is_empty());
}

#[test]
fn extra_fields_are_warnings() {
    let report = parse(b"FORMAT:Vereinsmeldeliste;8;EXTRA;\nDATEIENDE\n");
    assert!(report
        .diagnostics
        .iter()
        .any(|d| d.code == "DSV8_EXTRA_FIELD"));
    assert_eq!(error_codes(&report), Vec::<&'static str>::new());
}

#[test]
fn disqualification_status_mapping() {
    let input = "\
FORMAT:WETTKAMPFERGEBNISLISTE;8;
ABSCHNITT:1;01.01.2025;10:00;N;
WETTKAMPF:1;V;1;;100;F;GL;M;SW;;;
VEREIN:SV X;1234;1;GER;
PNERGEBNIS:1;V;1;0;DS;Disq, Dana;111111;1;M;2000;;SV X;1234;00:00:00,00;zu spät gestartet;;;
PNERGEBNIS:1;V;2;0;NA;Dns, Dan;111112;2;M;2000;;SV X;1234;00:00:00,00;;;;
PNERGEBNIS:1;V;3;0;AU;Auf, Gab;111113;3;M;2000;;SV X;1234;00:00:00,00;;;;
DATEIENDE
";
    let report = parse(input.as_bytes());
    assert_eq!(error_codes(&report), Vec::<&'static str>::new());
    let meet = &report.meet;
    assert_eq!(meet.results.len(), 3);
    let dq = meet.results.iter().find(|r| r.rating_id == 1).unwrap();
    assert!(matches!(&dq.status, ResultStatus::Disqualified(code) if code.0 == "zu spät gestartet"));
    assert!(dq.final_time.is_none()); // 00:00:00,00 -> None
    assert!(matches!(
        meet.results.iter().find(|r| r.rating_id == 2).unwrap().status,
        ResultStatus::Dns
    ));
    assert!(matches!(
        meet.results.iter().find(|r| r.rating_id == 3).unwrap().status,
        ResultStatus::Dnf
    ));
}

#[test]
fn garbage_input_never_panics() {
    let valid_utf8: &[&[u8]] = &[
        b"",
        b"\n\n\n",
        b"FORMAT:;\n:;\n:",
        b"FORMAT:WETTKAMPFERGEBNISLISTE;8;\nPNERGEBNIS:;;;;;;;;;;;;;;;;;;\nDATEIENDE\n",
        b"WETTKAMPF:99999999999999;X;9;;99999;Q;YY;Z;SW;;;\n",
        b"FORMAT:Vereinsmeldeliste;8;\r\nABSCHNITT: 1 ; 01.01.2025 ; 25:99 ; X ;\r\nDATEIENDE\r\n",
    ];
    for input in valid_utf8 {
        let report = parse(input); // must not panic, lenient Ok
        let _ = parse_strict(input); // must not panic
        let _ = error_codes(&report);
    }
    // Non-UTF-8 input cannot be borrowed from, so parse rejects it with an
    // error diagnostic, but parsing must still not panic.
    let not_utf8: &[&[u8]] = &[
        b"\xFF\xFE\x00\x01;::;;\n\xC3\x28:;;\n",
        b"FORMAT:Vereinsmeldeliste;8;\nVERANSTALTUNG:Name;Ort;25;AUTOMATISCH;\nPNMELDUNG:K\xC3",
    ];
    for input in not_utf8 {
        let err = Dsv8
            .parse(input, &ParseOptions::default())
            .expect_err("non-UTF-8 input must be rejected");
        assert!(err.diagnostics.iter().any(|d| d.code == "DSV8_NOT_UTF8"));
        let _ = parse_strict(input); // must not panic
    }
}

#[test]
fn crlf_and_whitespace_tolerated() {
    let input = b"FORMAT: Vereinsmeldeliste ; 8 ;\r\nABSCHNITT: 1 ; 04.01.2025 ; 09:00 ; N ;\r\nDATEIENDE\r\n";
    let report = parse(input);
    assert_eq!(error_codes(&report), Vec::<&'static str>::new());
    assert_eq!(report.meet.sessions.len(), 1);
    assert_eq!(report.meet.sessions[0].start_time, NaiveTime::from_hms_opt(9, 0, 0));
}
