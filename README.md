<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="logo/banner-dark-theme.svg">
    <img src="logo/banner-light-theme.svg" alt="dbdcx" width="180">
  </picture>
</p>
<p align="center"><strong>PEGELONLINE: German Water Levels</strong></p>

---

A [dbdcx](https://github.com/dbdcx/dbdc-extension-sdk) extension. The water levels and other readings of the gauges on
the federal waterways of Germany, from PEGELONLINE. [More](docs/pegelonline.md).

```sql
SELECT * FROM pegelonline_stations() LIMIT 10
```

```sh
bazel build //:pegelonline   # bazel-bin/pegelonline.wasm
bazel test //...
```

`dbdcx.yaml` declares the extension. A tag `v<version>` publishes a signed release, with the workflow of the SDK.
