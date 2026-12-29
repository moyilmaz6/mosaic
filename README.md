# Mosaic

A world map from Overture data. Kiln bakes it into a `.pmtiles` file; Mosaic draws it on iOS, Android and the web.

## Install

| | |
| --- | --- |
| Kiln | `brew install moyilmaz6/tap/kiln` |
| iOS | Xcode package `https://github.com/moyilmaz6/mosaic` |
| Web | `pnpm add https://github.com/moyilmaz6/mosaic/releases/download/v0.12.4/mosaic-0.12.4.tgz` |
| Android | `mosaic-0.12.4.aar` from the [release](https://github.com/moyilmaz6/mosaic/releases) |

## Bake

```sh
kiln run examples/jobs/rome.toml
```

Jobs: [`examples/jobs`](examples/jobs). Profiles: [`examples/profiles`](examples/profiles).

## Draw

```swift
let map = MapView()
map.tiles = URL(string: "https://your-host/rome.pmtiles")
map.look = URL(string: "https://your-host/look/style.toml")
```

Kotlin and TypeScript are the same. Start the look from [`examples/look`](examples/look). The tiles' host must
serve range requests with a strong `ETag`.

## License

[MIT](LICENSE). The climate grid in `crates/kiln_bake/data/climate.png` comes from the Köppen-Geiger maps by
[Beck et al. (2023)](https://doi.org/10.1038/s41597-023-02549-6), under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
