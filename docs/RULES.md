# Zoning rules: language reference

Rules say what Nimbrook must, or should, look like. The engine checks every rule against the city and its peak-hour model, and each rule that fails is a violation to resolve. The default pack is [`shared/rules/nimbrook-default.cpr`](../shared/rules/nimbrook-default.cpr); edit it live in the app's rules panel.

```text
rule hospital_access "Every home within 15 minutes of a hospital"
  every zone where use = residential
  must reach hospital within 15 min by any mode
```

## Shape of a rule

```text
rule NAME ["Title"] [hard | soft [weight N]]
  QUANTIFIER SUBJECT [where CONDITION]
  must|may PREDICATE
```

- **Name:** lower case letters, digits and `_`, unique in the file.
- **Title:** optional. The app shows it in place of the name.
- **Hard or soft:** hard rules (the default) must hold. A soft rule only adds its weight to the penalty when it fails. The weight defaults to 1.
- Line breaks and indentation don't matter. `#` starts a comment.

## Quantifiers

| Write | Means | Fails when |
|---|---|---|
| `every zone … must P` | every zone satisfies P | any zone does not |
| `no road … may P` | no road satisfies P | any road does |
| `at least 95% of zones … must P` | the share of zones satisfying P is at least 95% | the share is lower |
| `at least 95% of residents … must P` | the same, counting each zone by its residents | the share is lower |

`residents` and `jobs` count zones by their residents or jobs. They only work with `at least N% of`. A percentage can have one decimal place (`97.5%`), and shares are compared exactly, in whole numbers.

## Subjects and their attributes

| Subject | Attributes |
|---|---|
| `zone` | `use` (land use), `residents`, `jobs`, `district` (name), `name` |
| `road` | `class` (road class), `lanes` (each way), `speed` (km/h), `capacity` (vehicles/h each way), `length` (m), `peak_load` (vehicles/h in the peak, busier direction), `street` (name) |
| `hub` | `peak_passengers` (boardings plus alightings per peak hour), `limit` (passengers/h), `name` |
| `line` | `mode` (transit mode), `headway` (time), `capacity` (riders/h), `peak_load` (riders/h on the busiest stretch), `stops`, `name` |
| `stop` | `boardings`, `alightings` (riders per peak hour), `name` |
| `facility` | `kind` (facility kind), `capacity` (beds, pupils or crews; 0 for parks), `name` |

Singular and plural both work: `every road` and `every roads` mean the same.

**Values:**

- Land uses: `residential`, `commercial`, `industrial`, `park`.
- Road classes: `arterial` (shown as avenues), `collector` (streets) and `local` (local streets).
- Transit modes: `bus`, `tram`.
- Facility kinds: `hospital`, `school`, `fire_station`, `park`.
- Booleans: `true`, `false`.
- Text: names go in double quotes, for example `district = "Holvdale"`.

`park` is both a land use and a facility kind. The attribute it's compared with decides which.

## Predicates

**`reach FACILITY within TIME by MODES`** (zones, residents and jobs only). This uses the time from the zone to the nearest facility of that kind, by the fastest of the listed modes. The modes are `walk`, `car` and `transit`, joined with `or`; `any mode` means all three. Times are compared exactly, in tenths of a second. A zone with no reachable facility fails.

**`have CONDITION`** is any true-or-false expression over the subject's attributes. When it's a comparison, the app shows each failure's two sides, for example `peak_load 3,420 (limit 3,240)`.

## Expressions

| Kind | Operators |
|---|---|
| Arithmetic | `+ - * /`, and `-` in front of a value |
| Comparison | `= != < <= > >=` (one per comparison: write `a < b and b < c`) |
| Logic | `and`, `or`, `not`, with brackets for grouping |

From tightest to loosest: arithmetic, comparison, `not`, `and`, `or`.

**Times** need a unit: `s`, `min` or `h` (also `sec`, `seconds`, `minutes`, `hr`, `hours` and so on), as in `headway <= 10 min`. A time divided by a time is a plain number. A time times a number is a time.

## Mistakes

The engine reports every problem it finds, with its position and, where it can, a fix ("did you mean `hospital`?"). A rule with an error is skipped, and the rest of the file still runs. Problems appear inline in the editor while you type.

## What a rule reads

Each rule declares the derived quantities it depends on, such as times to hospitals by car, road loads or hub loads. Phase 8 uses those declarations to re-check only the rules a change can affect.
