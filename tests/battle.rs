use nmea_mwv::{facts_as_lines, lift_log, lift_sentence, xor_checksum, Arg, Lifted, Reject};

fn sentence(payload: &str) -> String {
    format!("${payload}*{:02X}", xor_checksum(payload))
}

fn int_pred(facts: &[nmea_mwv::Fact], pred: &str) -> i64 {
    match facts.iter().find(|f| f.pred == pred).map(|f| &f.args[1]) {
        Some(Arg::Int(value)) => *value,
        other => panic!("{pred}: {other:?}"),
    }
}

fn atom_pred<'a>(facts: &'a [nmea_mwv::Fact], pred: &str) -> &'a str {
    match facts.iter().find(|f| f.pred == pred).map(|f| &f.args[1]) {
        Some(Arg::Atom(value)) => value,
        other => panic!("{pred}: {other:?}"),
    }
}

fn assert_source(facts: &[nmea_mwv::Fact], source_id: &str, line: &str) {
    assert!(facts
        .iter()
        .all(|f| f.source_id == source_id && f.sentence == line));
}

fn assert_malformed_no_facts(line: &str) {
    match lift_sentence("nmea1", line) {
        Lifted::Rejected(Reject::Malformed(_)) => {}
        other => panic!("expected Malformed for {line}, got {other:?}"),
    }
}

#[test]
fn good_mwv_stores_angle_tenths_and_speed_thousandths() {
    let line = sentence("WIMWV,214.8,R,0.1,K,A");
    assert_eq!(line, "$WIMWV,214.8,R,0.1,K,A*28");
    match lift_sentence("nmea1", &line) {
        Lifted::Facts(facts) => {
            assert_eq!(atom_pred(&facts, "sentence"), "mwv");
            assert_eq!(atom_pred(&facts, "mwv_status"), "A");
            assert_eq!(int_pred(&facts, "wind_angle_e1deg"), 2148);
            assert_eq!(atom_pred(&facts, "wind_ref"), "R");
            assert_eq!(int_pred(&facts, "wind_speed_e3"), 100);
            assert_eq!(atom_pred(&facts, "wind_speed_unit"), "K");
            assert_source(&facts, "nmea1", &line);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn mwv_status_v_emits_status_and_no_wind_speed() {
    let line = sentence("WIMWV,214.8,R,0.1,K,V");
    assert_eq!(line, "$WIMWV,214.8,R,0.1,K,V*3F");
    match lift_sentence("nmea1", &line) {
        Lifted::Facts(facts) => {
            assert_eq!(atom_pred(&facts, "mwv_status"), "V");
            assert!(facts.iter().all(|f| f.pred != "wind_speed_e3"));
            assert!(facts.iter().all(|f| f.pred != "wind_angle_e1deg"));
            assert_source(&facts, "nmea1", &line);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn bad_checksum_emits_no_facts() {
    match lift_sentence("nmea1", "$WIMWV,214.8,R,0.1,K,A*00") {
        Lifted::Rejected(Reject::BadChecksum { expected, found }) => {
            assert_eq!(expected, 0x28);
            assert_eq!(found, 0x00);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn missing_checksum_emits_no_facts() {
    match lift_sentence("nmea1", "$WIMWV,214.8,R,0.1,K,A") {
        Lifted::Rejected(Reject::MissingChecksum) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn unknown_sentence_is_rejected() {
    match lift_sentence(
        "nmea1",
        "$GPGGA,123519,4807.038,N,01131.000,E,1,08,0.9,545.4,M,46.9,M,,*47",
    ) {
        Lifted::Rejected(Reject::UnknownSentence(id)) => assert_eq!(id, "GGA"),
        other => panic!("{other:?}"),
    }
    match lift_sentence(
        "nmea1",
        &sentence("GPVTG,054.7,T,034.4,M,005.5,N,010.2,K,A"),
    ) {
        Lifted::Rejected(Reject::UnknownSentence(id)) => assert_eq!(id, "VTG"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn malformed_unit_or_reference_is_rejected() {
    assert_malformed_no_facts(&sentence("WIMWV,214.8,R,0.1,X,A"));
    assert_malformed_no_facts(&sentence("WIMWV,214.8,Q,0.1,K,A"));
    assert_malformed_no_facts(&sentence("WIMWV,214.8,,0.1,K,A"));
    assert_malformed_no_facts(&sentence("WIMWV,214.8,R,0.1,,A"));
}

#[test]
fn empty_mwv_fields_emit_no_fact_for_that_field() {
    let line = sentence("WIMWV,,R,,K,A");
    match lift_sentence("nmea1", &line) {
        Lifted::Facts(facts) => {
            assert!(facts.iter().all(|f| f.pred != "wind_angle_e1deg"));
            assert!(facts.iter().all(|f| f.pred != "wind_speed_e3"));
            assert_eq!(atom_pred(&facts, "wind_ref"), "R");
            assert_eq!(atom_pred(&facts, "wind_speed_unit"), "K");
            assert!(facts.iter().any(|f| f.pred == "sentence"));
            assert_source(&facts, "nmea1", &line);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn extra_fractional_digits_are_rejected() {
    assert_malformed_no_facts(&sentence("WIMWV,214.80,R,0.1,K,A"));
    assert_malformed_no_facts(&sentence("WIMWV,214.8,R,0.1001,K,A"));
}

#[test]
fn angle_past_360_is_rejected() {
    assert_malformed_no_facts(&sentence("WIMWV,360.1,R,0.1,K,A"));
    let line = sentence("WIMWV,360.0,R,0.1,K,A");
    match lift_sentence("nmea1", &line) {
        Lifted::Facts(facts) => assert_eq!(int_pred(&facts, "wind_angle_e1deg"), 3600),
        other => panic!("{other:?}"),
    }
}

#[test]
fn status_outside_a_or_v_is_rejected() {
    assert_malformed_no_facts(&sentence("WIMWV,214.8,R,0.1,K,Q"));
}

#[test]
fn talker_may_vary() {
    let line = sentence("IIMWV,045.0,T,12.5,N,A");
    match lift_sentence("nmea1", &line) {
        Lifted::Facts(facts) => {
            let sentence_fact = facts.iter().find(|f| f.pred == "sentence").unwrap();
            assert_eq!(sentence_fact.args[2], Arg::Atom("II".into()));
            assert_eq!(int_pred(&facts, "wind_angle_e1deg"), 450);
            assert_eq!(atom_pred(&facts, "wind_ref"), "T");
            assert_eq!(int_pred(&facts, "wind_speed_e3"), 12500);
            assert_eq!(atom_pred(&facts, "wind_speed_unit"), "N");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn facts_as_lines_quotes_atoms() {
    let line = sentence("WIMWV,214.8,R,0.1,K,A");
    match lift_sentence("nmea1", &line) {
        Lifted::Facts(facts) => {
            let text = facts_as_lines(&facts);
            assert!(text.contains("sentence('nmea1', 'mwv', 'WI')."));
            assert!(text.contains("wind_angle_e1deg('nmea1', 2148)."));
            assert!(text.contains("wind_speed_e3('nmea1', 100)."));
            assert!(text.contains(&format!("lifted_from('nmea1', '{line}').")));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn rejected_lines_do_not_consume_ids() {
    let log = format!(
        "{}\n{}\n{}\n",
        sentence("WIMWV,214.8,R,0.1,K,A"),
        "$WIMWV,214.8,R,0.1,K,A*00",
        sentence("WIMWV,,,,,V")
    );
    let lifted = lift_log(&log);
    let ids: Vec<_> = lifted
        .iter()
        .filter_map(|(_, item)| match item {
            Lifted::Facts(facts) => Some(facts[0].source_id.clone()),
            Lifted::Rejected(_) => None,
        })
        .collect();
    assert_eq!(ids, vec!["nmea1", "nmea2"]);
}

#[test]
fn lowercase_checksum_is_accepted() {
    let payload = "WIMWV,214.8,R,0.1,K,A";
    let line = format!("${payload}*{:02x}", xor_checksum(payload));
    assert!(matches!(lift_sentence("nmea1", &line), Lifted::Facts(_)));
}

#[test]
fn every_single_bit_checksum_flip_is_rejected() {
    let good = sentence("WIMWV,214.8,R,0.1,K,A");
    let Lifted::Facts(_) = lift_sentence("nmea1", &good) else {
        panic!("fixture");
    };
    let (payload, _) = good[1..].split_once('*').unwrap();
    for bit in 0..8 {
        let bad = format!("${payload}*{:02X}", xor_checksum(payload) ^ (1 << bit));
        match lift_sentence("nmea1", &bad) {
            Lifted::Rejected(Reject::BadChecksum { .. }) => {}
            other => panic!("bit {bit}: {other:?}"),
        }
    }
}
