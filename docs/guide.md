# nmea-mwv guide

## Why the checksum comes first

NMEA 0183 sentences are text. A flipped bit can turn a wind speed into a different wind speed and still look like a sentence. The checksum is an XOR, so it catches any single-bit change in the payload. `nmea-mwv` refuses the sentence before field parsing when the checksum fails. That refusal is the whole output: `Lifted::Rejected`, with no facts.

`nmea-lift` uses the same checksum rule for GGA, DPT, DBT, and RMC. `nmea-course` uses it for VTG, HDT, and GLL. This crate lifts MWV. The three crates stay separate.

## Field layout

The address is five characters: two talker characters and a three-character sentence id.

`MWV` fields used here:

| Index | Field |
|---|---|
| 0 | wind angle, degrees |
| 1 | reference `R` or `T` when field 0 is present |
| 2 | wind speed |
| 3 | unit `K`, `M`, or `N` when field 2 is present |
| 4 | status `A` or `V`, optional |

An empty field 0 emits no `wind_angle_e1deg` fact. An empty field 1 emits no `wind_ref` fact. An empty field 2 emits no `wind_speed_e3` fact. An empty field 3 emits no `wind_speed_unit` fact. An empty or missing field 4 emits no `mwv_status` fact.

When field 0 is present, field 1 must be `R` or `T`. `R` is relative. `T` is true. When field 2 is present, field 3 must be `K`, `M`, or `N`. `K` is kilometres per hour. `M` is metres per second. `N` is knots. Letter `Q` as a reference is malformed. Letter `X` as a unit is malformed.

Status `A` emits the present measurement fields. Status `V` emits `mwv_status` and does not invent a wind speed or a wind angle. Status other than `A` or `V` is malformed.

## Integer units

Tenths of a degree keep a one-decimal wind angle exact:

```text
214.8 degrees = 2148 tenths
045.0 degrees = 450 tenths
```

A missing fraction means zeros. A second fractional digit is rejected. Angle stops at 360.0 degrees, the same cap `nmea-lift` uses for RMC course.

Thousandths of the stated speed unit keep a three-decimal wind speed exact:

```text
0.1 = 100 thousandths
12.5 = 12500 thousandths
```

A fourth decimal in the speed field is rejected. The stored integers are not converted through `f64`. The speed integer stays in the unit named by `wind_speed_unit`. This crate does not convert kilometres per hour or metres per second into knots.

## Worked rejection

```text
$WIMWV,214.8,R,0.1,K,A*00
```

The payload `WIMWV,214.8,R,0.1,K,A` has checksum `28`. The lifter returns `BadChecksum { expected: 0x28, found: 0x00 }` and emits no `wind_speed_e3` fact. A later query for that wind speed must fail because the fact was never written.

## Composing with nmea-lift, nmea-course, and closed-kb

1. Frame or split the log into lines.
2. Pass GGA, DPT, DBT, and RMC lines to `nmea-lift`.
3. Pass VTG, HDT, and GLL lines to `nmea-course`.
4. Pass MWV lines to `nmea-mwv`.
5. Concatenate `facts_as_lines` for every accepted sentence.
6. Query `closed-kb`. A missing wind speed is a query gap, not a lift success.

An MWV line given to `nmea-lift` is `UnknownSentence`. An MWV line given to `nmea-course` is `UnknownSentence`. A GGA line given to `nmea-mwv` is `UnknownSentence`. The caller chooses the crate from the sentence id.

The lifter and the query engine stay separate so a checksum failure cannot be mistaken for a failed rule.
