//! Lift NMEA 0183 MWV wind sentences into ground facts.
//!
//! The checksum is required. A rejected sentence yields no facts.
//! Wind angle is integer tenths of a degree. Wind speed is integer
//! thousandths of the stated unit.
//!
//! ```
//! use nmea_mwv::{lift_sentence, Arg, Lifted};
//!
//! let line = "$WIMWV,214.8,R,0.1,K,A*28";
//! match lift_sentence("nmea1", line) {
//!     Lifted::Facts(facts) => {
//!         let angle = facts.iter().find(|fact| fact.pred == "wind_angle_e1deg").unwrap();
//!         assert_eq!(angle.args[1], Arg::Int(2148));
//!     }
//!     Lifted::Rejected(reason) => panic!("{reason:?}"),
//! }
//! ```

#![forbid(unsafe_code)]

/// One ground fact, written so another crate can parse the text form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub pred: String,
    pub args: Vec<Arg>,
    pub source_id: String,
    pub sentence: String,
}

/// Fact argument. Integers stay integers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arg {
    Atom(String),
    Int(i64),
}

/// Why a sentence produced no facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reject {
    MissingDollar,
    MissingChecksum,
    BadChecksum { expected: u8, found: u8 },
    UnknownSentence(String),
    Malformed(String),
}

/// Result of lifting one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lifted {
    Facts(Vec<Fact>),
    Rejected(Reject),
}

/// MWV reference letters accepted by this crate.
///
/// `R` is relative. `T` is true. Any other letter is malformed. An empty
/// reference field emits no fact.
pub const MWV_REFERENCE_LETTERS: &str = "RT";

/// MWV wind-speed unit letters accepted by this crate.
///
/// `K` is kilometres per hour. `M` is metres per second. `N` is knots.
/// Any other letter is malformed. An empty unit field emits no fact.
pub const MWV_UNIT_LETTERS: &str = "KMN";

/// Lift every non-empty line. Ids are `nmea1`, `nmea2`, ... in acceptance order.
/// Rejected lines keep their line number and do not consume an id.
pub fn lift_log(text: &str) -> Vec<(usize, Lifted)> {
    let mut next = 1usize;
    let mut out = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let id = format!("nmea{next}");
        let lifted = lift_sentence(&id, line);
        if matches!(lifted, Lifted::Facts(_)) {
            next += 1;
        }
        out.push((index + 1, lifted));
    }
    out
}

/// Lift one sentence. `source_id` is copied onto every fact.
pub fn lift_sentence(source_id: &str, line: &str) -> Lifted {
    let line = line.trim();
    let Some(body) = line.strip_prefix('$') else {
        return Lifted::Rejected(Reject::MissingDollar);
    };
    let Some((payload, checksum_text)) = body.split_once('*') else {
        return Lifted::Rejected(Reject::MissingChecksum);
    };
    if checksum_text.len() != 2 || payload.contains('*') {
        return Lifted::Rejected(Reject::Malformed("checksum field".into()));
    }
    let Ok(found) = u8::from_str_radix(checksum_text, 16) else {
        return Lifted::Rejected(Reject::Malformed("checksum digits".into()));
    };
    let expected = xor_checksum(payload);
    if expected != found {
        return Lifted::Rejected(Reject::BadChecksum { expected, found });
    }
    let mut fields = payload.split(',');
    let Some(address) = fields.next() else {
        return Lifted::Rejected(Reject::Malformed("empty address".into()));
    };
    if address.len() != 5 || !address.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Lifted::Rejected(Reject::Malformed("address".into()));
    }
    let talker = &address[..2];
    let sentence = &address[2..];
    let fields: Vec<&str> = fields.collect();
    let parsed = match sentence {
        "MWV" => parse_mwv(source_id, line, talker, &fields),
        other => return Lifted::Rejected(Reject::UnknownSentence(other.to_string())),
    };
    match parsed {
        Ok(facts) => Lifted::Facts(facts),
        Err(reason) => Lifted::Rejected(Reject::Malformed(reason)),
    }
}

/// XOR of the payload bytes. The payload excludes `$` and `*hh`.
pub fn xor_checksum(payload: &str) -> u8 {
    payload.bytes().fold(0u8, |acc, byte| acc ^ byte)
}

/// Render facts as lines ending in `.` so a fact file can be loaded elsewhere.
pub fn facts_as_lines(facts: &[Fact]) -> String {
    let mut out = String::new();
    for fact in facts {
        out.push_str(&fact.pred);
        out.push('(');
        for (i, arg) in fact.args.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            match arg {
                Arg::Atom(text) => {
                    out.push('\'');
                    out.push_str(&text.replace('\'', "''"));
                    out.push('\'');
                }
                Arg::Int(value) => out.push_str(&value.to_string()),
            }
        }
        out.push_str(").\n");
    }
    out
}

fn fact(pred: &str, args: Vec<Arg>, source_id: &str, sentence: &str) -> Fact {
    Fact {
        pred: pred.to_string(),
        args,
        source_id: source_id.to_string(),
        sentence: sentence.to_string(),
    }
}

fn atom(text: &str) -> Arg {
    Arg::Atom(text.to_string())
}

fn field<'a>(fields: &'a [&str], index: usize) -> &'a str {
    fields.get(index).copied().unwrap_or("")
}

fn parse_mwv(
    source_id: &str,
    line: &str,
    talker: &str,
    fields: &[&str],
) -> Result<Vec<Fact>, String> {
    let status = field(fields, 4);
    if !status.is_empty() && status != "A" && status != "V" {
        return Err("MWV status".into());
    }
    let mut facts = vec![fact(
        "sentence",
        vec![atom(source_id), atom("mwv"), atom(talker)],
        source_id,
        line,
    )];
    if !status.is_empty() {
        facts.push(fact(
            "mwv_status",
            vec![atom(source_id), atom(status)],
            source_id,
            line,
        ));
    }
    facts.push(fact(
        "lifted_from",
        vec![atom(source_id), atom(line)],
        source_id,
        line,
    ));
    if status == "V" {
        return Ok(facts);
    }
    let angle = field(fields, 0);
    let reference = field(fields, 1);
    if !angle.is_empty() {
        if reference != "R" && reference != "T" {
            return Err("MWV reference".into());
        }
        let tenths = parse_angle_e1deg(angle)?;
        facts.push(fact(
            "wind_angle_e1deg",
            vec![atom(source_id), Arg::Int(tenths)],
            source_id,
            line,
        ));
        facts.push(fact(
            "wind_ref",
            vec![atom(source_id), atom(reference)],
            source_id,
            line,
        ));
    } else if !reference.is_empty() {
        if reference != "R" && reference != "T" {
            return Err("MWV reference".into());
        }
        facts.push(fact(
            "wind_ref",
            vec![atom(source_id), atom(reference)],
            source_id,
            line,
        ));
    }
    let speed = field(fields, 2);
    let unit = field(fields, 3);
    if !speed.is_empty() {
        if unit != "K" && unit != "M" && unit != "N" {
            return Err("MWV unit".into());
        }
        let thousandths = parse_decimal_scaled(speed, 3).map_err(|_| "MWV speed".to_string())?;
        facts.push(fact(
            "wind_speed_e3",
            vec![atom(source_id), Arg::Int(thousandths)],
            source_id,
            line,
        ));
        facts.push(fact(
            "wind_speed_unit",
            vec![atom(source_id), atom(unit)],
            source_id,
            line,
        ));
    } else if !unit.is_empty() {
        if unit != "K" && unit != "M" && unit != "N" {
            return Err("MWV unit".into());
        }
        facts.push(fact(
            "wind_speed_unit",
            vec![atom(source_id), atom(unit)],
            source_id,
            line,
        ));
    }
    Ok(facts)
}

fn parse_angle_e1deg(text: &str) -> Result<i64, String> {
    let tenths = parse_decimal_scaled(text, 1).map_err(|_| "MWV angle".to_string())?;
    if tenths > 3600 {
        return Err("MWV angle out of range".into());
    }
    Ok(tenths)
}

/// Parse a non-negative decimal into an integer scaled by 10^scale.
/// Extra fractional digits are rejected. Missing fraction means zeros.
fn parse_decimal_scaled(text: &str, scale: u32) -> Result<i64, ()> {
    if text.is_empty() || text.starts_with('-') {
        return Err(());
    }
    let (whole, frac) = match text.split_once('.') {
        Some((whole, frac)) => (whole, frac),
        None => (text, ""),
    };
    if whole.is_empty() || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return Err(());
    }
    if !frac.bytes().all(|b| b.is_ascii_digit()) || frac.len() as u32 > scale {
        return Err(());
    }
    let mut value: i64 = whole.parse().map_err(|_| ())?;
    let mut frac_value: i64 = if frac.is_empty() {
        0
    } else {
        frac.parse().map_err(|_| ())?
    };
    for _ in frac.len() as u32..scale {
        frac_value *= 10;
    }
    for _ in 0..scale {
        value = value.checked_mul(10).ok_or(())?;
    }
    value.checked_add(frac_value).ok_or(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn published_mwv_checksum_matches() {
        let line = "$WIMWV,214.8,R,0.1,K,A*28";
        match lift_sentence("nmea1", line) {
            Lifted::Facts(facts) => {
                let angle = facts.iter().find(|f| f.pred == "wind_angle_e1deg").unwrap();
                assert_eq!(angle.args[1], Arg::Int(2148));
                let speed = facts.iter().find(|f| f.pred == "wind_speed_e3").unwrap();
                assert_eq!(speed.args[1], Arg::Int(100));
                assert!(facts
                    .iter()
                    .all(|f| f.source_id == "nmea1" && f.sentence == line));
            }
            other => panic!("expected facts, got {other:?}"),
        }
    }

    #[test]
    fn bad_checksum_emits_no_facts() {
        let line = "$WIMWV,214.8,R,0.1,K,A*00";
        match lift_sentence("nmea1", line) {
            Lifted::Rejected(Reject::BadChecksum { expected, found }) => {
                assert_eq!(found, 0);
                assert_ne!(expected, 0);
            }
            other => panic!("expected checksum rejection, got {other:?}"),
        }
    }

    #[test]
    fn mwv_angle_is_tenths_of_a_degree() {
        let line = "$IIMWV,045.0,T,12.5,N,A*0C";
        match lift_sentence("nmea2", line) {
            Lifted::Facts(facts) => {
                let angle = facts.iter().find(|f| f.pred == "wind_angle_e1deg").unwrap();
                assert_eq!(angle.args[1], Arg::Int(450));
                let speed = facts.iter().find(|f| f.pred == "wind_speed_e3").unwrap();
                assert_eq!(speed.args[1], Arg::Int(12500));
            }
            other => panic!("expected facts, got {other:?}"),
        }
    }
}
