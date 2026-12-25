<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="logo/banner-dark-theme.svg">
    <img src="logo/banner-light-theme.svg" alt="dbdcx" width="180">
  </picture>
</p>
<p align="center"><strong>USGS: Earthquakes</strong></p>

---

A [dbdcx](https://github.com/dbdcx/dbdc-extension-sdk) extension. The earthquakes of the ComCat catalog worldwide, by
time, magnitude and area, from the U.S. Geological Survey. [More](docs/usgs.md).

```sql
SELECT * FROM usgs_earthquakes('2024-01-01', endtime => '2024-01-08', minmagnitude => 5) LIMIT 10
```

```sh
bazel build //:usgs   # bazel-bin/usgs.wasm
bazel test //...
```

`dbdcx.yaml` declares the extension. A tag `v<version>` publishes a signed release, with the workflow of the SDK.
