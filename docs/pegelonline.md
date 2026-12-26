# pegelonline

A [dbdcx](https://github.com/dbdcx/dbdc-extension-sdk) extension. The water levels and other readings of the gauges on the federal waterways of Germany, from PEGELONLINE.

It is a port of the functions for this source in the DuckDB extension [opendata](https://github.com/am2222/duckdb-opendata),
and keeps their names, arguments and columns.

| Function | |
| --- | --- |
| [`pegelonline_stations`](#pegelonline_stations) | German waterway gauges and their current readings |
| [`pegelonline_measurements`](#pegelonline_measurements) | German waterway gauge readings, last 31 days |

An argument that is left out or NULL has its default. Some names are words of SQL and need quotes, e.g. `"end" => …`.

A value that does not have the type of its column is NULL.

## Access

The host has to grant the functions the origin `https://www.pegelonline.wsv.de`. In a browser the source also has to allow requests from other origins (CORS).

## Functions

### pegelonline_stations

`pegelonline_stations()`: German waterway gauges and their current readings.

```sql
SELECT * FROM pegelonline_stations() LIMIT 10
```

| Column | Type | |
| --- | --- | --- |
| `uuid` | varchar | Unique id of the gauge. |
| `number` | varchar | Official number of the gauge (Pegelnummer). |
| `shortname` | varchar | Short name of the gauge, at most 40 characters. |
| `longname` | varchar | Name of the gauge, at most 255 characters. |
| `km` | double | Position of the gauge along the waterway, km. |
| `agency` | varchar | Waterways and shipping office that runs the gauge. |
| `longitude` | double | Longitude, decimal degrees (WGS84). |
| `latitude` | double | Latitude, decimal degrees (WGS84). |
| `water` | json | The waterway: shortname and longname. |
| `timeseries` | json | The gauge's time series: shortname (W water level, Q discharge, ...), unit, equidistance (minutes between readings), currentMeasurement and gaugeZero (height of the gauge's zero). |

### pegelonline_measurements

`pegelonline_measurements(station, timeseries => …, start => …, end => …)`: German waterway gauge readings, last 31 days.

```sql
SELECT * FROM pegelonline_measurements('KAUB', start => now() - interval '1 day') LIMIT 10
```

| Argument | Type | Default | |
| --- | --- | --- | --- |
| `station` | varchar | required | the gauge's uuid, number or short name (from pegelonline_stations), e.g. KAUB |
| `timeseries` | varchar | W | short name of the gauge's time series: W is the water level, Q the discharge, ... |
| `start` | timestamp with time zone | 31 days ago | first time, e.g. `now() - interval '1 day'`; at most 31 days back |
| `end` | timestamp with time zone | now | last time |

| Column | Type | |
| --- | --- | --- |
| `timestamp` | timestamp with time zone | Time of the reading. |
| `value` | double | The reading, in the time series' unit (cm for most water levels; see pegelonline_stations). |

## How it reads

Planning sends no requests: the columns are part of the extension, and wrong arguments fail there.

One request returns all records.

Requests are sent up to 3 times if they fail or the server answers 500, 502, 503 or 504. Events for the log of the host are
`read`, with the `rows`, and `retry`, with the `url` and the `status`.

## Build and test

`bazel build //:pegelonline` builds `bazel-bin/pegelonline.wasm`. `bazel test //...` runs the tests, rustfmt and clippy:

- `unit_test` tests the parts of the reader.
- `read_test` runs the compiled extension with `dbdcx-driver`, which answers its requests with short excerpts of real answers
  in `tests/`.
- `hyper_test_chromium` installs the extension in Hyper and plans the functions there. It sends no requests.

### How this repository uses the SDK

The SDK is the Bazel module `dbdcx`, pinned to a commit in `MODULE.bazel`. It brings the rule `dbdcx_rust`, the crate
`dbdcx` with its Arrow crates, the test hosts and the lint tests. Bazel reads some things only from the root module, so
this repository repeats them and has to update them with the pin:

- the Rust toolchain (`MODULE.bazel`)
- `.bazelversion`, and the flags of `.bazelrc`, e.g. for the isolated crates of the SDK
- the SDK workflow commit in `.github/workflows/build.yml` and `.github/workflows/release.yml`

To change the SDK and the extension together, point Bazel to a local checkout in `.bazelrc.user`, which git ignores:

```
common --override_module=dbdcx=/absolute/path/to/dbdc-extension-sdk
```

Afterwards push the SDK, update `commit` in `MODULE.bazel` and in both workflows, and test without the override.

## License

The functions are from [duckdb-opendata](https://github.com/am2222/duckdb-opendata), which is under the
[MIT license](../LICENSE-duckdb-opendata). The data:

| Source | License | Attribution |
| --- | --- | --- |
| [pegelonline](https://www.pegelonline.wsv.de/) | Data licence Germany – Zero – Version 2.0 (DL-DE→Zero-2.0) | Wasserstraßen- und Schifffahrtsverwaltung des Bundes (WSV), PEGELONLINE |
