# Step 6: relief, stars, atmosphere, polish

The plan for build step 6 of `plans/mosaic.md`: "Relief, stars, atmosphere, polish against the Apple captures",
after which MOY sees "The finished look". It is the last step of the build order. `plans/mosaic.md`,
`plans/tessera.md`, `plans/look.md`, `plans/sdk.md` and `AGENTS.md` decide; this file serves them.

## Settled with MOY

On 28 November 2026:

1. **The elevation source is AWS Terrain Tiles.** MOY: "Yes, go with Terrain Tiles". The question put to MOY named
   the download: 309 MB for the world at zooms 0 to 6 and 28 MB for Rome, fetched on the home server. Copernicus
   GLO-90 and NOAA's ETOPO 2022 were measured and set aside: Copernicus has no seabed and costs about 76 GB for
   the world; ETOPO 2022 takes most of its land from FABDEM, whose licence mirrors list as non-commercial.
2. **Phones wait until the end of the whole build**, as in `plans/step5.md`. Simulators and emulators until then.

Not yet put to MOY: how Kiln reads the files, the credits the map shows, and anything about stars, atmosphere and
polish.

## Facts

Measured on 28 November 2026, read-only.

- Terrain Tiles: `https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png`. Web Mercator tiles of
  256 by 256 pixels, zooms 0 to 15, PNG with 8-bit RGB, not interlaced. A height in metres is
  `R * 256 + G + B / 256 - 32768`. Land and seabed, the whole world.
- Sizes: the world at zooms 0 to 6 is 5,461 files and 308.6 MB. Rome's box at zoom 12 is 304 files and 28.2 MB.
- Its sources: ETOPO1 for the ocean at every zoom and for land at zooms 0 to 3, GMTED at zooms 4 to 6, SRTM from
  zoom 7, EU-DEM from zoom 9 in Europe, ArcticDEM north of 60°N. The objects are dated 2016 and 2017.
- Its credits are listed at `https://github.com/tilezen/joerd/blob/master/docs/attribution.md`; several sources
  carry their own required line, and placement is to be "reasonable to the medium".
- How others credit: Apple, Google and Mapbox each show one small link on the map that opens a list of credits.
