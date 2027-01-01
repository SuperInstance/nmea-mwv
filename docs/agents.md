# nmea-mwv agent contract

## Call

- `lift_sentence(source_id, line) -> Lifted`
- `lift_log(text) -> Vec<(line_number, Lifted)>`
- `facts_as_lines(facts) -> String`
- `xor_checksum(payload) -> u8` where `payload` excludes `$` and `*hh`
- `MWV_REFERENCE_LETTERS` is `RT`
- `MWV_UNIT_LETTERS` is `KMN`

## Success

`Lifted::Facts` is a non-empty vector. Every fact has the same `source_id` and the same original `sentence`. Predicates are only `sentence`, `lifted_from`, `mwv_status`, `wind_angle_e1deg`, `wind_ref`, `wind_speed_e3`, and `wind_speed_unit`.

## Failure

`Lifted::Rejected` means emit nothing for that line. Record the line number and the `Reject` value. Do not retry by stripping the checksum.

## Invariants

- A rejected line does not consume a `nmeaN` id.
- Integers are the stored values. Do not round-trip them through `f64` before a later equality check.
- `facts_as_lines` quotes every atom.
- Wind angle is tenths of a degree. Wind speed is thousandths of the stated unit.
- Angle and speed extra fractional digits are `Malformed`.
- An empty angle, reference, speed, unit, or status field emits no fact for that field.
- A present angle field requires reference `R` or `T`. A present speed field requires unit `K`, `M`, or `N`.
- Status, when present, is `A` or `V`.
- Status `V` emits `mwv_status` and no wind speed.
- Unknown sentence ids, including `GGA`, `DPT`, `DBT`, `RMC`, `VTG`, `HDT`, and `GLL`, are `UnknownSentence`.

## Does not prove

A good checksum does not prove that the anemometer is correct or that the talker is the intended device. A lifted wind angle is not a heading, and a speed in `K` is not a knot speed.

## Out of scope

Serial I/O, framing, GGA, DPT, DBT, RMC, VTG, HDT, GLL, AIS, Quilt storage, query answering, unit conversion among `K`, `M`, and `N`, and endpoint generation. Those jobs belong to the caller or to `nmea-lift`, `nmea-course`, and `nmea-lines`.
