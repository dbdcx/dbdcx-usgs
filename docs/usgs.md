# usgs

A [dbdcx](https://github.com/dbdcx/dbdc-extension-sdk) extension. The earthquakes of the ComCat catalog worldwide, by time, magnitude and area, from the U.S. Geological Survey.

It is a port of the functions for this source in the DuckDB extension [opendata](https://github.com/am2222/duckdb-opendata),
and keeps their names, arguments and columns.

| Function | |
| --- | --- |
| [`usgs_earthquakes`](#usgs_earthquakes) | USGS earthquake catalog |

An argument that is left out or NULL has its default. Some names are words of SQL and need quotes, e.g. `"limit" => …`.

Geometries are WKT. SQL casts them: `geometry::geography`.

A value that does not have the type of its column is NULL.

Times are as the source has them, many in milliseconds since 1970.

## Access

The host has to grant the functions the origin `https://earthquake.usgs.gov`. In a browser the source also has to allow requests from other origins (CORS).

## Functions

### usgs_earthquakes

`usgs_earthquakes(starttime, endtime => …, minmagnitude => …, maxmagnitude => …, minlatitude => …, maxlatitude => …, minlongitude => …, maxlongitude => …, limit => …)`: USGS earthquake catalog.

```sql
SELECT * FROM usgs_earthquakes('2024-01-01', endtime => '2024-01-08', minmagnitude => 5) LIMIT 10
```

| Argument | Type | Default | |
| --- | --- | --- | --- |
| `starttime` | varchar | required | ISO date or time, e.g. 2024-01-01 |
| `endtime` | varchar |  | defaults to now |
| `minmagnitude` | double |  |  |
| `maxmagnitude` | double |  |  |
| `minlatitude` | double |  |  |
| `maxlatitude` | double |  |  |
| `minlongitude` | double |  |  |
| `maxlongitude` | double |  |  |
| `limit` | bigint | 20000 | max events (the service caps at 20000) |

| Column | Type | |
| --- | --- | --- |
| `id` | varchar | Unique id of the event: the current preferred id, usually a two-letter network code plus a network-assigned code (e.g. us2013mqbd). May change over time. |
| `mag` | double | Magnitude of the event, the USGS preferred (official) estimate; typically -1.0 to 10.0. See magType. |
| `magType` | varchar | Method used to calculate the preferred magnitude, e.g. Md, Ml, Ms, Mw, Me, Mi, Mb, MLg. |
| `place` | varchar | Text description of the named region near the event: a nearby city or a Flinn-Engdahl region name. |
| `time` | bigint | origin time, ms since epoch |
| `updated` | bigint | Time the event was most recently updated, in milliseconds since the Unix epoch (UTC). |
| `tsunami` | bigint | 1 for large events in oceanic regions (the event page links to NOAA tsunami information), 0 otherwise. Does not mean a tsunami occurred. |
| `sig` | bigint | significance 0-1000 |
| `url` | varchar | Link to the USGS event page. |
| `geometry` | varchar (WKT) | epicentre point, EPSG:4326 (z = depth in km) |

## How it reads

Planning sends no requests: the columns are part of the extension, and wrong arguments fail there.

One request returns all records.
Records are parsed one by one.

Requests are sent up to 3 times if they fail or the server answers 500, 502, 503 or 504. Events for the log of the host are
`read`, with the `rows`, and `retry`, with the `url` and the `status`.

## Build and test

`bazel build //:usgs` builds `bazel-bin/usgs.wasm`. `bazel test //...` runs the tests, rustfmt and clippy:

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
| [usgs](https://earthquake.usgs.gov/fdsnws/event/1/) | Public Domain (U.S. Government work) | U.S. Geological Survey Earthquake Hazards Program |
