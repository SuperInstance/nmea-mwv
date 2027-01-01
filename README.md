# nmea-mwv

[Source](https://github.com/SuperInstance/nmea-mwv) · [API docs](https://docs.rs/nmea-mwv) · [crates.io](https://crates.io/crates/nmea-mwv)

`nmea-mwv` turns NMEA 0183 MWV wind sentences into ground facts. A fact is a predicate, integer or atom arguments, a source id, and the original sentence. The crate checks the checksum before it emits anything. A rejected sentence produces no facts.

This is a lifter. It does not open a serial port, answer queries, or store facts in a database. `nmea-lift` stays the crate for GGA, DPT, DBT, and RMC. `nmea-course` stays the crate for VTG, HDT, and GLL.

## Install

```sh
cargo add nmea-mwv
```

Library name: `nmea_mwv`.

## Level 1 — lift one sentence

```rust
use nmea_mwv::{lift_sentence, Lifted};

let line = "$WIMWV,214.8,R,0.1,K,A*28";
match lift_sentence("nmea1", line) {
    Lifted::Facts(facts) => {
        for fact in facts {
            println!("{} {:?}", fact.pred, fact.args);
        }
    }
    Lifted::Rejected(reason) => println!("rejected: {reason:?}"),
}
```

The checksum is the XOR of every byte between `$` and `*`, written as two hex digits. `*28` is the checksum of that MWV example. Change one payload byte and the sentence is rejected.

## Level 2 — lift a log

`lift_log` reads lines. Empty lines are skipped. Accepted sentences receive ids `nmea1`, `nmea2`, and so on, in acceptance order. A rejected line keeps its 1-based line number and does not consume an id.

```rust
use nmea_mwv::{lift_log, Lifted};

let log = "$WIMWV,214.8,R,0.1,K,A*28\n$WIMWV,214.8,R,0.1,K,A*00\n";
for (line_no, lifted) in lift_log(log) {
    match lifted {
        Lifted::Facts(facts) => println!("line {line_no}: {} facts", facts.len()),
        Lifted::Rejected(reason) => println!("line {line_no}: {reason:?}"),
    }
}
```

## Level 3 — hand facts to a query engine

`facts_as_lines` writes each fact as a clause that `closed-kb` can parse:

```text
sentence('nmea1', 'mwv', 'WI').
mwv_status('nmea1', 'A').
lifted_from('nmea1', '$WIMWV,...*28').
wind_angle_e1deg('nmea1', 2148).
wind_ref('nmea1', 'R').
wind_speed_e3('nmea1', 100).
wind_speed_unit('nmea1', 'K').
```

Atoms are single-quoted. A quote inside an atom is doubled. Integers stay integers. The query engine is a separate crate. This crate only produces the text.

## What each sentence becomes

| Sentence | Facts | Units |
|---|---|---|
| `MWV` with status `A` | `sentence`, `lifted_from`, and `mwv_status`, `wind_angle_e1deg`, `wind_ref`, `wind_speed_e3`, and `wind_speed_unit` when those fields are present | tenths of a degree; thousandths of the stated speed unit; status, reference, and unit atoms |
| `MWV` with status `V` | `sentence`, `mwv_status`, `lifted_from` | status atom `V` |

Wind angle `214.8` degrees is `2148` tenths of a degree. Wind speed `0.1` is `100` thousandths of the stated unit. The unit stays the letter on the wire: `K` is kilometres per hour, `M` is metres per second, `N` is knots. This crate does not convert among those units.

An empty angle, reference, speed, unit, or status field emits no fact for that field. A present angle field requires reference `R` or `T`. A present speed field requires unit `K`, `M`, or `N`. Status, when present, must be `A` or `V`.

Status `V` emits `mwv_status` and does not invent a wind speed. It also does not invent a wind angle. Status other than `A` or `V` is malformed.

Any two-letter talker is accepted. The sentence id is the last three characters of the five-character address, so `WIMWV` and `IIMWV` both work.

## Rejections

| `Reject` | Meaning |
|---|---|
| `MissingDollar` | the line does not start with `$` |
| `MissingChecksum` | there is no `*hh` field |
| `BadChecksum { expected, found }` | the XOR does not match |
| `UnknownSentence` | the id is not `MWV` |
| `Malformed` | a required field is missing, non-numeric, or out of range |

A malformed sentence with a good checksum is still rejected. Angle extra fractional digits are rejected because the stored unit is tenths of a degree. Speed extra fractional digits are rejected because the stored unit is thousandths. Angle stops at 360.0 degrees. Reference other than `R` or `T` is malformed. Unit other than `K`, `M`, or `N` is malformed.

## Level 4 — what a successful lift does not prove

A good checksum shows that the bytes between `$` and `*` match the two hex digits. It does not show that the anemometer is correct, that the talker is the device you meant, or that a later query interpreted the units correctly. `lifted_from` preserves the sentence so a later check can compare the facts with the source line. A lifted wind angle is not a heading. A lifted speed in `K` is not a knot speed.

The battle tests lift one good MWV, one MWV status `V`, reject a bad checksum, reject a missing checksum, reject an unknown sentence, reject a malformed unit or reference, keep ids stable across a rejected line, and check empty fields, extra fractional digits, the angle cap, and lowercase checksum digits.

## For agents

1. Call `lift_sentence` or `lift_log`. Do not invent facts for a `Rejected` result.
2. Keep `source_id` and `sentence` with every fact you forward.
3. Treat units as integers. Do not convert `wind_angle_e1deg` or `wind_speed_e3` through floating point if a later check needs the same integer.
4. Pass `facts_as_lines` to a query engine only after you have dropped rejected lines.
5. Read [docs/guide.md](docs/guide.md) for the field layout and [docs/agents.md](docs/agents.md) for the call contract.

## Related crates

- [`nmea-lines`](https://crates.io/crates/nmea-lines): frames bytes into sentences first
- [`nmea-lift`](https://crates.io/crates/nmea-lift): lifts GGA, DPT, DBT and RMC
- [`nmea-course`](https://crates.io/crates/nmea-course): lifts VTG, HDT and GLL
- [`nmea-void`](https://crates.io/crates/nmea-void): names an MWV status `V` as VOID
- [`nmea-quantity`](https://crates.io/crates/nmea-quantity): gives a lifted integer its scale and unit
- [`closed-kb`](https://crates.io/crates/closed-kb): answers questions over the facts

## License

MIT OR Apache-2.0.
