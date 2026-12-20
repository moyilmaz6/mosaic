# The look

Everything that decides how the map looks: the style file and the art it names. Written with MOY on 27 November
2026; every part here was agreed by MOY before it was written. A part that is not here is not designed: it goes to
MOY as a question and is never assumed. `plans/mosaic.md` is the north star this file serves.

## What the look is

- A folder: the style file, plus the fonts, icons and models the style names.
- The app hands it to the SDK, from inside the app or from a URL, and can swap it at any time.
- Files load by name, only when needed: a model when it first comes into view, a script's font when that script
  first appears.
- Kiln never touches it. Kiln bakes tiles and nothing else. A tile only names a model, the way it names a road
  shield's network.
- Pin and bubble images are not part of the look. They come from the app at runtime.

## The style file

1. **One text file holds the whole look.** It is plain text in the same form as the bake profile, so the repository
   has one way of writing configuration.
2. **It speaks only in classes.** For each layer it says which classes get which look.
3. **No gaps and no defaults.** Every class in the tileset gets a look or is hidden on purpose. Mosaic checks the
   style against the tileset and refuses one with a gap, naming the class. The check covers art too: a missing
   font, icon or model is reported by name. The renderer has no look of its own.
4. **A value can change with zoom, and with day and night.** Nothing else. There are no formulas.
5. **Day and night are two colour sets in the same file.** The app gives one number between night and day, and
   Mosaic blends, so dusk is smooth.
6. **Order belongs to the style:** which layer draws over which. The one exception is physical order, such as a
   bridge over a road, which comes from the data.
7. **A restyle is instant.** A new file goes in, the lookup tables are swapped, and tiles are untouched.

## What the style sets

Each kind has a fixed set and no more.

| Kind | The style sets |
| --- | --- |
| Shapes | Fill colour |
| Lines | Width, colour, edge line, dashes, end shape |
| Volumes | Roof and wall colours |
| Models | Which model file each model name uses; tint; floodlight |
| Labels | Font, size, colour, outline, icon, how dense, which classes win, case, letter-spacing, wrap width, and how long an icon shows |
| Relief | Strength, ocean depth tint; lit by the one light |
| Globe and sky | Space, stars, atmosphere, haze, clouds, polar caps, the one light, its tints and occlusion |

## Fonts

Fonts are one chain, not a setting. For each piece of text Mosaic looks for a font that can draw it, in this order:

1. The fonts the app supplies, in the order the look lists them.
2. The device's fonts, as the last resort.

The app's choice is what it hands in:

- Supply everything: the map looks identical everywhere and never touches a device font.
- Supply only a brand font: that text is the app's own, and other scripts fall back to the device.
- Supply nothing: the map uses device fonts throughout.

Two limits:

- A browser page cannot read installed fonts. On the web the look supplies a font for every script it wants shown;
  a script with no font is reported by name and not drawn.
- Reading device fonts works on the iOS simulator and the Android emulators, as built in step 4. It is not yet
  checked on a real phone. A platform that refuses behaves like the web.

## Icons

Icons arrive as images, the same way pin images do, so there is one way of drawing an image. The style can tint a
single-colour icon, for night.

## Exact entries

The exact names and form of every entry in the style file, and the folder's layout, are fixed when their kind is
built, agreed by MOY, and then written into this file. Until they are here, nobody assumes them. The rules above
bound them.

### The file

Signed off by MOY on 27 November 2026 as built in step 2. This replaces the step 1 form.

- First, `space` (behind the globe), `stars`, `globe` (the bare surface, where no tile draws), `north_cap` and
  `south_cap`.
- Then two colour sets, `[colours.day]` and `[colours.night]`, with the same names in both. A colour is
  `"#rrggbb"` and is written only there. Everywhere else a colour is a name from the sets.
- Then one `[[layer]]` per layer, in draw order, first drawn first. Each has `name`, the tileset layer it styles,
  and exactly one of `[layer.fill]`, `[layer.line]`, `[layer.label]`, `[layer.relief]`, `[layer.volume]` and
  `[layer.model]`.
- Every volume and model layer comes after every fill, line and relief layer; a style that orders them otherwise
  is refused. Label layers may sit anywhere.
- A view too heavy to draw whole gives up far trees first. MOY on 9 December 2026, offered simpler far versions of
  the trees: "I want to keep it simple. We can also measure the effect of this. Also, from what I see with Apple,
  they reduced the tree amount rather than lowered resolution." The main session's rule, told to MOY: among volume
  and model layers, one listed later in the style is kept before one listed earlier, each from its nearest tile
  outward; the example look lists trees, then buildings. Landmarks are kept before both.
  The limit starts at 2,000,000 raised triangles a frame (the SDK's `raisedTriangleLimit`). On 9 December 2026, told that the richer trees bring a wide
  tilted view of Rome on a 2560x1600 screen to 1.97 million, that plane-heavy test cities lose their farthest 15
  to 27% of trees there, and that the phone uses about a third of it, MOY on leaving it at 2 million: "Yes, leave
  it".
- Any number or colour may be stops, `[[zoom, value], ...]`: ascending by zoom, linear between, held beyond the
  ends, read at the camera's zoom.
- Mosaic blends every colour between its night and day values by the light, a number from 0 to 1.
- A label's colours do not blend: its text, outline and icon tint take the day value from light 0.5 up and the
  night value below it, so a label stays readable at dusk. MOY, 8 December 2026: "A, flip labels".
  A venue name does the same. MOY on 9 December 2026, asked whether venue names keep switching colour at dusk
  like map labels: "Yes, keep it".
- A pixel in the style is a point: a CSS pixel on the web, a point on iOS, a dp on Android. Agreed by MOY on 28
  November 2026, so a width looks the same on every screen. Everything is still drawn at the screen's full
  sharpness.
- The file is `style.toml`, at the root of the look folder. As built in step 3; MOY was not asked about the name.
- A style may name layers and classes a tileset does not hold. A class the tileset holds and the style does not
  name is refused, naming it. So is a colour name missing from either set.
- The style names a border's plain and `_disputed` classes, never a view class.

### Shapes

- `[layer.fill]`: one entry per class, a colour name or `"hidden"`.

### Lines

- `[layer.line]`: one entry per class, `"hidden"` or a table.
- `width`: the line itself, in pixels. `colour`. `end`: `"round"`, `"butt"` or `"square"`, the shape of a real
  end; it does not change with zoom.
- `edge = { width, colour }`, optional: the edge line, in pixels on each side. A real end's shape applies to it too.
- `dash = [on, off]`, optional: pixels along the line. Dashes apply to the line, not to its edge line.

### Labels

Signed off by MOY on 28 November 2026 as built in step 4 ("Yes, you can."), on the web, the iOS simulator and the
Android emulators. This covers "Fonts and icons" and "Venue names" below too.

- `[layer.label]`: one entry per class, `"hidden"` or a table.
- `font`: a face's name. `size`, in points; 0 at a zoom means not shown there. `colour`.
- `text`: the lines, top to bottom, each `"name"` or `"code"`. The name is the one the language order picks.
- `priority`: which classes win, higher first, across every label layer. Within a priority the tile's rank
  decides.
- `padding`: points kept clear around the label. `repeat`: the least distance, in points, between two shown labels
  of the same text.
- `outline = { width, colour }`, optional.
- `icon = { name, tint }`, optional, and `tint` optional in it. With a code as its text the icon is a shield: it
  is widened to fit the code, which is drawn centred on it.
- A label on a path follows it, is never upside down, and draws no icon.
- Added in step 6, signed off by MOY on 29 November 2026 ("Yes, I sign off step 6"):
  - `case = "upper"`, optional: the text is drawn in capitals, a code too.
  - `tracking`, optional: space added between letters, 0 to 0.5 em, in Latin, Greek and Cyrillic.
  - `wrap`, optional: the width a name wraps at, 2 to 20 em.
  - `until`, optional in `icon`: a zoom from 0 to 24. Below it the icon draws; from it on the label is plain text
    centred on its point.
  - `repeat` holds between labels of the same text in any label layer.
  - A name with an icon takes the side of its point that hides the fewest other points.
  - A code on an icon is drawn without an outline, in the outline's colour where the label has one. The main
    session's rule, told to MOY at the sign-off.
- Pins, bubbles and venue names are placed first. A map name that one of them would partly cover is not drawn.
- A street name is not drawn across a landmark model. MOY on 9 December 2026, shown "Via Nicola Salvi" across the
  Colosseum's rim and two street names across St Peter's beside Apple's Colosseum, where the landmark's own name
  sits on the model and the street name on its road, and asked whether to keep street names off landmark models:
  "sure". A landmark's own name and icon stay on it.
- On a tilted view a label keeps more clear space around it the farther away it is, so the far half is as calm as
  the near half; a flat view is unchanged. MOY on 9 December 2026, shown a tilted night view of Rome with 189 of
  our labels beside Apple's, which has roughly a third as many and spreads them evenly from near to far, and asked
  whether to thin out far labels on tilted views: "Yes, thin them".

### Fonts and icons

- `[fonts.<face>]`: `weight`, `italic`, and one entry per script, by its ISO 15924 code, listing font files in
  chain order: `Latn = ["NotoSans-Regular.ttf"]`. An unknown code or an empty list is refused, naming it.
- Font files are in the look's `fonts/` folder. `.ttc` collections and variable fonts are read.
- For each character Mosaic takes the first font that has it: the script's chain, then the face's `Latn` chain,
  then the device's font for that script, language, weight and slant. With none, the label does not show and the
  script is reported once by name.
- A symbol with no font is the exception: an emoji, an arrow, anything that is not a letter, a digit or a space.
  The label shows without it, and the character is reported once. MOY on 11 December 2026, shown a Kharkiv
  footpath named with a dog emoji whose whole name was hidden and whose report blamed Cyrillic, and offered to
  keep that or draw the name without the symbol: "Yes, do B".
- A font file is fetched when its script first appears, once.
- Icons are `icons/<name>@<n>x.png`, with n from 1 to 3 for the screen's scale. A missing font file or icon is
  reported by name when first needed.
- The look in `examples/look` uses Noto Sans for every script, 42 files and 45 MB, fetched by `tools/look/fonts.sh`
  for building and checking. Which fonts a shipped app carries is not decided; MOY chooses.

### Venue names

- `[pins.title]`, optional as a whole: without it no venue name is drawn.
- `font`, `size`, `colour` and `padding`, all required, and an optional `outline`, as for labels. A `size` of 0 at
  a zoom means not shown there, so its stops set the zoom venue names show from.
- A venue name sits centred under its pin's picture, for a pin drawn on its own and not inside a bubble. The more
  important pin's name wins, and a tap on the name is a tap on its pin.
- `[pins.detail]`, optional, with the same fields: the second line under a venue name, a pin's `detail`. Without it no
  detail is drawn, and it is refused without `[pins.title]`. Its `padding` is the space between the two. Name and
  detail are one label and show together; where its `size` is 0 the name shows alone. MOY on 19 December 2026, from
  issue #74: "Approve the triage".
- `quiet`, optional in both: the colour for a pin that is `quiet`, by day and by night as any colour. Without it a
  quiet pin's text takes `colour`. MOY on 19 December 2026, from issue #79: "Approve the triage".

### Volumes, models and light

Signed off by MOY on 28 November 2026 as built in step 5 ("Yes, you can"), on the web, the iOS simulator and the
Android emulators.

- `[layer.volume]`: one entry per class, `"hidden"` or `{ roof, wall }`, both colour names.
- `[layer.model]`: one entry per model name, `"hidden"` or `{ file, tint, floodlight }`. `file` is a file
  in the look's `models/` folder, ending in `.glb`; `tint` is a colour that multiplies the model's own;
  `floodlight`, optional, is a colour that lights the model from below, strongest at the ground and fading with
  height. An entry without one draws as before. These are the models the tiles place, which today is trees.
- `[[landmark]]`: one entry per landmark, placed by the renderer and not by the tiles (`mosaic.md`, "Where
  landmark models go"; MOY on 9 December 2026: "Yes, move landmarks to runtime"). The main session's form:
  `file`, `tint` and `floodlight` as in `[layer.model]`; `at`, longitude and latitude of the model's origin;
  `turn`, degrees clockwise from north that the model's +y faces; `from`, the first zoom it is drawn at; `size`,
  optional, a scale from 1/64 to 255/64, 1 if left out. All but `floodlight` and `size` are required.
  - A building piece at least half under a drawn landmark's ground plan is not drawn. Below `from`, and until
    the model's file has arrived, the ordinary building shows; the swap is one frame, with no fade.
  - The file is asked for one zoom before `from`, when the landmark's surroundings are in view.
  - Street names keep off every landmark; its own name and icon stay on it.
  - In a view too heavy to draw whole, landmarks are kept first.
- `[light]`, required, with all seven entries: `azimuth`, the direction the light comes from in degrees clockwise
  from north; `elevation`, 10 to 90 degrees above the horizon; `shadow`, 0 to 1, how much a roof or the ground
  darkens out of the sun; `landmark_shadow`, 0 to 1, the same for the surface of a `[[landmark]]` model, in
  place of `shadow` (the shadow a landmark casts on the ground and on buildings stays at `shadow`; the models
  the tiles place keep `shadow`); `occlusion`, 0 to 1, how much of the sky's light is taken where heights stand close
  around; `sun` and `sky`, colour names, the tints of the sun's and the sky's light. The light is fixed to the
  map's north. The last three were added in step 6, signed off by MOY on 29 November 2026.
  `landmark_shadow` is 0.25 against `shadow` 0.4: the light comes from the north-west, so a landmark's front
  that faces south or east read dark by day (Casa Batlló, Madrid's Royal Palace, Plaza Mayor). MOY on 10 December
  2026, shown three such fronts now and with a lighter shade, and an ordinary district both ways, and offered
  leaving it, a lighter shade everywhere (the city reads flatter) or a lighter shade on landmark models only,
  which was recommended: "Let's follow your recommendation."
- A roof in the light keeps its brightness and takes the sun's tint: sunlit faces lean warm, shaded faces cool
  (MOY, 29 November 2026: "Yes, go for Apple's warmth"). A roof or the ground out of the sun darkens by `shadow`;
  a wall sees half the sky and darkens more; every face and the ground darken by `occlusion` where heights stand
  close around. Buildings and models cast shadows on the ground and on each other.
- Models the tiles place (trees) cast their shadow and soft shade near the eye only. A model layer's
  `shadows_from` is a zoom, 0 to 24, as seen at the model: from there the shadow grows, whole half a zoom nearer;
  absent, such models cast at every distance. MOY on 10 December 2026, shown that tree-heavy views of Milan and
  Florence run at 80 to 100 frames a second on an iPhone 15 Pro Max because every tree is drawn three times
  (picture, shadow, soft shade), that without tree shadows the far view does not visibly change while close up
  the trees look unanchored, and Apple's close trees on a soft dark patch with none far away, and asked whether to
  build "trees keep their shadows close up only": "Yes, build it". The example look's 16.5 is the main session's
  number. Landmarks, markers and buildings cast as before.
- The shadow reach and the triangle limit are values an app sets at run time. MOY on 10 December 2026: "why not
  make these config or SDK values or something we can dynamically choose per device to tune it?"; told that the
  look holds the default reach, the SDK overrides it, the triangle limit is an SDK value, and the map does not
  tune itself: "sounds good". They are `placedShadowsFrom` and `raisedTriangleLimit` (`plans/sdk.md`).
- The example look's light, MOY on 9 December 2026, shown four settings side by side: "Yes, B2". Elevation 40,
  shadow 0.4, occlusion 0.55, a near-neutral sun (`#ffecd0`) and a cooler sky (`#e4ecf8`): stronger form, and the
  city keeps its colour.
- A model file is binary glTF 2.0 with one node and one mesh: positions, normals, indices and each part's base
  colour. Textures, skins and animation are not read; a file with them is reported by name and not drawn.
- A model file may carry a colour on each vertex, which multiplies the part's base colour: soft shading baked in
  when the model is made. MOY on 9 December 2026, shown the five Rome landmarks with it: "the new landmarks looks
  really good. I think it's just like much closer and like nicer". A file without it draws as before.
- Landmarks are floodlit at night, each one by its own choice, since not every landmark is lit in real life. MOY
  on 9 December 2026, shown a prototype of lit windows, floodlit landmarks and a pool of light on the ground next
  to Apple Maps at night: "I like that all those like landmarks are shiny"; asked whether to drop the windows and
  the ground glow and keep floodlit landmarks with a per-landmark off switch: "Okay, let's follow your advice".
  The example look's `floodlight` colour is black by day and warm (`#ffdcae`) at night; its five Rome landmarks
  name it, its trees do not.
- A model file is fetched when a model first comes into view. A missing file is reported by name.
- Pins and names are drawn over buildings and models, never hidden by them.
- The example look has four tree models (broadleaf, pine, cypress, young), made by `tools/landmarks/`; the bake
  profile picks each tree's kind, size and turn from the tree's own id. MOY on 9 December 2026, shown them before
  and after: "these trees are not bad. We can keep them", and "I think we could do better".
- Trees are a regional mix. MOY on 9 December 2026, asked whether to start with a regional tree mix: "Yes, regional
  mix"; asked whether the bake learns a tree's region from a world climate map kept in the repository: "Yes,
  climate map"; and of the map's file, "Yes, you can download and use it". The example look now has eighteen tree
  kinds, made by `tools/landmarks/`. The bake profile reads the Köppen–Geiger climate (Beck et al. 2023, CC BY 4.0,
  credited in the tiles) where each tree stands, maps it to one of eight regions (mediterranean, oceanic,
  continental, boreal, subtropical, tropical, desert, steppe), and picks the kind from that region's weighted mix
  by the tree's own id.
  Humid subtropical climate (Cfa) beyond 35 degrees of latitude plants the oceanic mix. MOY on 10 December 2026,
  told that Milan fell under "subtropical" and so got fan palms, eucalyptus and rain trees, and asked whether
  northern Italy should get the temperate mix (planes, lindens, oaks): "Yes, fix the mix". The 35 degrees is the
  main session's line: it keeps Sydney, Buenos Aires and Shanghai subtropical and moves Milan, Venice, Istanbul,
  New York and Tokyo.
  The mediterranean mix plants date palms only below 300 m. MOY on 10 December 2026, told that the map planted
  date palms in Ankara beside Anıtkabir, that Ankara shares its climate class with Antalya, Izmir and Barcelona,
  and offered to leave it, to drop palms from the mix, or to plant them only below about 300 m: "C, palms below
  300 m"; asked whether the rule covers the mediterranean mix only, so that desert and tropical highland cities
  keep their palms: "Yes, Mediterranean only". The bake reads the height from the elevation files it already
  holds, as a new value `altitude_m`. Told that holding the fine data whole would stop a planet bake, and
  offered a coarse world grid (about 2 km a pixel) or the fine data behind a cache, with twenty places measured
  the same side of 300 m by both: "Yes, use A", the coarse grid. Ankara's 120 palms became other mediterranean
  kinds; Antalya, Izmir and Istanbul bake as before.
- A tree model has no fixed triangle limit. MOY on 9 December 2026, when the fan palm could not match its concept
  inside a limit of 226 triangles the main session had set: "Yes we can have more triangles! I've never set the
  magic 200 number", "let's not do something subpar just because of magic numbers!". A tree takes the triangles its
  shape needs, and the cost is measured in frame time on the map.
- A tree that does not come out well from photographs is built from a concept image in the map's own tree style,
  drawn by an image model from our trees and a photograph: MOY's idea on 9 December 2026 for the birch and the fan
  palm, and of the six concepts shown, "Yes, build both" (the third birch, the first fan palm).

### Relief, stars and atmosphere

Signed off by MOY on 29 November 2026 as built in step 6 ("Yes, I sign off step 6"), on the web (WebGPU and
WebGL2), the iOS simulator and the Android emulators.

- The eucalyptus, the plane and the young tree were built the same way on 9 December 2026, from concepts the main
  session picked while MOY was away (eucalyptus 1, plane 3, young 3), then measured on MOY's iPhone: the street
  view went from 120 to 114 to 118 frames per second and no other view moved. MOY: "Yes, keep all three".
- St Peter's is repainted, not rebuilt: a pale blue-grey dome and grey nave roofs where it had a dark dome and
  terracotta roofs. MOY on 9 December 2026, shown the model beside photographs: "Yes, repaint".
- Rome has seven more landmarks: the Trevi Fountain, the Spanish Steps with Trinità dei Monti, the Arch of
  Constantine, Sant'Agnese in Agone, Santa Maria Maggiore, the Pyramid of Cestius and the Palazzo della Civiltà
  Italiana. MOY approved the list on 9 December 2026 ("Yes, approve") and, shown each beside its photograph and
  on the map by day and at night, signed them off: "Yes, sign off". The ground is flat, so the Spanish Steps rise
  6.5 m, not their real 23 m.
- Milan has nine places in thirteen models: the Duomo, the Galleria Vittorio Emanuele II's glass roof, the
  Castello Sforzesco, the Arco della Pace, Milano Centrale, Bosco Verticale's two towers, the UniCredit tower,
  Torre Velasca, Santa Maria delle Grazie and CityLife's three towers. MOY approved the list on 9 December 2026
  ("Yes, approve") and, shown each beside its photograph and on the map by day and at night: "generally, I think
  these are all good. At night, some of their colors kind of change, but I think it's good enough to sign off."
- Glass and planted towers are floodlit cool at night, stone landmarks warm. The warm light turned glass beige
  and trees yellow. MOY on 9 December 2026, shown Bosco Verticale, the UniCredit tower and CityLife at night with
  the warm light, with none and with a cool one (`floodlight_cool`, `#a9c6ee` at night): "Yes, use B".
- Rome's Stadio Olimpico and Milan's San Siro are landmarks, each one model over the hundred or two pieces the
  data has for it. MOY on 9 December 2026: "Yes, stadiums", and, shown each beside its photograph and on the map
  by day and at night, both lit cool: "Yes, sign off".
- Florence, Venice and Naples have twenty-one models between them. MOY on 9 December 2026, shown the list:
  "Yes, approve". Florence has nine: the Duomo, Giotto's Campanile, the Baptistery, Palazzo Vecchio, the Ponte
  Vecchio, Santa Croce, Santa Maria Novella, Palazzo Pitti and Stadio Artemio Franchi (lit cool). A bridge is a
  model standing on the flat water, its arches open. MOY on 9 December 2026, shown each beside its photograph
  and on the map by day and at night: "Yes, sign off".
- Venice has six: St Mark's Basilica, St Mark's Campanile with the Loggetta, the Doge's Palace, the Rialto
  Bridge, Santa Maria della Salute and San Giorgio Maggiore with its bell tower. MOY on 9 December 2026, shown
  each beside its photograph and on the map by day and at night: "Yes, sign off".
- Naples has six: Castel Nuovo, Castel dell'Ovo, Castel Sant'Elmo, San Francesco di Paola with its colonnade,
  the Galleria Umberto I and Stadio Diego Armando Maradona (lit cool). The Galleria is its glass cross, dome and
  entrance fronts; the four corner blocks are the map's own buildings. Its vaults sit on the map's block at
  15 m, not at their true 25 m, so the dome is 10 m lower than the real one: MOY on 9 December 2026, shown both,
  "B". MOY on 9 December 2026, shown each of the six beside its photograph and on the map by day and at night:
  "Yes, sign off".
- Spain has forty models in five cities. MOY on 10 December 2026, shown the list per city with the rest held:
  "the list is approved". Barcelona nine, Madrid nine, Seville eight, Valencia nine, Granada five. The ground
  stays flat under them: MOY the same day, asked whether to explore raising the ground for hill cities: "Not now,
  stay flat".
- Barcelona has nine: the Sagrada Família (as it stands in 2026: fourteen spires, the cross on the tower of
  Jesus, no spires on the Glory front), Casa Batlló, Casa Milà, the Cathedral, the Arc de Triomf, the Columbus
  Monument, Torre Glòries (lit cool), the Palau Nacional and Camp Nou (lit cool; the new three-tier bowl without
  its roof, which is not installed). MOY on 10 December 2026, shown each beside its photograph and on the map by
  day and at night, and told where they fall short (Casa Batlló's front faces away from the sun and reads dark by
  day; Torre Glòries' skin is coarse patches): "Yeah, I think the Barcelona looks good."
- Madrid has nine: the Royal Palace, Almudena Cathedral, Plaza Mayor (the Casa de la Panadería alone; the
  square's ranges are the map's own buildings), the Puerta de Alcalá, the Palacio de Cibeles, the Metropolis
  Building, the Temple of Debod with its two gateways, the Santiago Bernabéu (lit cool) and the Puerta de Europa
  towers (lit cool). MOY on 10 December 2026, shown each beside its photograph and on the map by day and at
  night, and told where they fall short (the Royal Palace's white stone reads grey by day from the courtyard
  side and Plaza Mayor's salmon front reads dark brown by day, both facing away from the sun; the Temple of Debod
  is tiny, true to size): "I think the Madrid is also good."
- Madrid has a tenth, so Spain has forty-one: the Casa de la Carnicería, facing the Panadería across Plaza
  Mayor. MOY on 10 December 2026, told that the square read from the south but not from the north with the
  Panadería alone: "Yes, add it"; shown it beside its photograph, on the map by day and at night, and the square
  with both houses from the north and the south: "Yes, sign off".
- Seville has eight: the Cathedral and the Giralda (two models; the tower stands in a square the cathedral
  leaves empty), Plaza de España with its four bridges on the map's canal, the Torre del Oro, the Metropol
  Parasol, the Maestranza bullring, the Triana Bridge and the Alamillo Bridge. The two bridges stand on the
  map's flat water over its road lines, their decks lowered to meet the roads. MOY on 10 December 2026, shown
  each beside its photograph and on the map by day and at night, and told where they fall short (the Triana's
  arches and rings show only close up; the Alamillo's white pylon reads grey by day): "Yes, sign off".
- Valencia has nine: five of the City of Arts and Sciences (L'Hemisfèric, the Palau de les Arts, the Museu de
  les Ciències, L'Àgora and, for L'Oceanogràfic, its lily-shaped restaurant), the Cathedral with the Micalet, La
  Lonja de la Seda, the Mercado Central and the Torres de Serranos. MOY on 10 December 2026, shown each beside
  its photograph and on the map by day and at night, and told where they fall short (the Palau's shells meet at
  a blunter point than the real one; the Àgora's upper half is plain grey glazing; the Torres' moat shows as two
  stone aprons at the towers' feet; the Lonja's orange roof is its strongest colour): "Yes, sign off".
- Granada has five, which completes Spain's forty-one: three for the Alhambra (the Alcazaba, the Nasrid Palaces
  and the Palace of Charles V, side by side as one place in one stone), the Generalife, and the Cathedral with
  the Royal Chapel. MOY on 10 December 2026, shown each beside its photograph and on the map by day and at
  night, the Alhambra's three together, and told where they fall short (on flat ground the Comares Tower rises
  27 m above the courts, not the 45 m seen from the valley, and the Generalife's tower stands only a little
  above its hall; the Palace of Charles V's roof is its largest surface from the map's tilt; the cathedral's
  front is plainer than the real one): "Yes, sign off".
- Turkey's landmark cities are Istanbul, Ankara, Izmir and Antalya. MOY on 10 December 2026, asked to approve
  Istanbul, Ankara, Izmir, Antalya and Bursa: "We don't need Bursa". Istanbul gets more than the others: MOY
  the same day, "let's pay extra attention to Istanbul because I know it's full of landmarks and historical
  places".
- Turkey has forty-nine models in four cities. MOY on 10 December 2026, shown the list per city with the rest
  held: "Approved but pay the highest effort for Anitkabir because Turkish people take it personal otherwise".
  Istanbul thirty-two: Hagia Sophia, the Blue Mosque, Topkapı Palace (three models), Hagia Irene, the
  Hippodrome's obelisks, Süleymaniye, the New Mosque, the Spice Bazaar, the Grand Bazaar, Rüstem Pasha Mosque,
  Beyazıt Tower, Little Hagia Sophia, Galata Tower, Galata Bridge, the Republic Monument, Dolmabahçe Palace with
  its clock tower and its mosque (three models), Çırağan Palace, Ortaköy Mosque, Rumeli Fortress, the Bosphorus
  Bridge, the Fatih Sultan Mehmet Bridge, the Maiden's Tower, Beylerbeyi Palace, Çamlıca Mosque, Haydarpaşa
  Station, and the stadiums of Beşiktaş, Fenerbahçe and Galatasaray. Ankara six: Anıtkabir, Kocatepe Mosque,
  Atakule, the Grand National Assembly, the 1937 railway station, the Victory Monument. Izmir six: the Clock
  Tower, Konak Mosque, the Asansör, Konak Pier, Alsancak Station, Folkart Towers. Antalya five: Hadrian's Gate,
  Yivli Minare, the Clock Tower, Hıdırlık Tower, Kesik Minare.
- Antalya has five, in one stone (`limestone`) across the old town where the real ones share it: Hadrian's Gate
  between its two towers, Yivli Minare with its mosque, the Clock Tower, Hıdırlık Tower and Kesik Minare as
  restored. MOY on 10 December 2026, shown each beside its photograph and on the map by day and at night, and
  told where they fall short (the Clock Tower and Hıdırlık Tower are small and read from zoom 17; Kesik Minare's
  roof is inferred, no photograph since the restoration showing it whole; the map's "Saat Kulesi" label sits 50
  to 80 m off the tower, from the place data): "Yes, sign off".
- Five of Ankara's six are signed off: Kocatepe Mosque (white with dark lead domes and dark minaret cones),
  Atakule on its plinth, the Grand National Assembly under dark copper roofs, the 1937 railway station and the
  Victory Monument, whose figures are a dark bronze (`bronze_dark`: `bronze` read green, and every Atatürk
  figure takes the dark one). MOY on 10 December 2026, shown each beside its photograph and on the map by day
  and at night, and told where they fall short (the monument reads as a statue only from zoom 19 and its
  horse's head hangs nearly vertical; Kocatepe's small half-domes are left out; the Assembly's inner gardens
  are placed from a description; the station's track side and roof are guessed): "Yes, sign off". Anıtkabir is
  shown on its own.
- Anıtkabir is two models that join at the plaza's edge, in the yellow travertine (`honey`) with pale paving:
  the Hall of Honour with the Ceremonial Plaza, its porticoes and towers, the flag and İnönü's sarcophagus;
  and the Road of Lions with its two towers, the men's and the women's statue groups and the twenty-four
  lions at true size. MOY had asked for "the highest effort for Anitkabir because Turkish people take it
  personal otherwise"; it had its own strict review. MOY on 10 December 2026, shown both beside photographs,
  on the map by day and at night, and beside Apple Maps' plain blocks, and told where they fall short (the
  lions read as lions only from about zoom 20.6; the statue groups have no faces or carved clothing; the
  entrance stair is paved flat): "Yes, sign off". Ankara's six are signed off.
- Izmir has six: the Clock Tower and Alsancak Station in one honey stone (`honey`), Konak Mosque's door and
  Konak Pier's glass roof in one `turquoise`, the city's red tile (`brick_vermilion`) on the pier, the station
  and the Asansör's brick, and Folkart Towers with their wave and slanted crowns. MOY on 10 December 2026,
  shown each beside its photograph and on the map by day and at night, and told where they fall short (the
  Clock Tower's carved tiers and the mosque's blue tiles read only up close; the Asansör's bridge ends in the
  air, the cliff it reaches not being on the flat map; Folkart's wave and crowns are simpler than the real
  ones): "Yes, sign off".
- The two Bosphorus bridges rise in an arc. MOY on 10 December 2026, shown the Fatih Sultan Mehmet Bridge
  level at its true 64 m, said of it: "the bridge itself is nice", but "there's a giant jump" and it "looks
  like it was just put there, but doesn't look like it belongs there"; shown it lowered onto the road and
  with the deck rising from the map's road at each shore to 40 m at mid-span, and asked whether the arc goes
  on both: "Yes, we should use Arc and also get rid of the road that's there, or like maybe raise it up. I
  don't know what we should do about the road. But yeah, that yellow thing under looks really bad."
- The map's road is not drawn under a bridge model. MOY on 10 December 2026, shown hiding it against raising
  it onto the deck as a table over the four trade-offs, and told what hiding changes (the deck is the road,
  the same for the bridges already signed off, road shields keep off a bridge, streets and rivers passing
  under stay): "Yes, build the hide version". A line class or a label class says so in the look with
  `under_landmark = "hidden"`; the bridge classes and the road shields carry it.
- Thirty-one of Istanbul's thirty-two were signed off by area; the Grand Bazaar's roof was sent back (below). Every Ottoman
  mosque is in one white stone (`marble`) with `lead` domes and dark minaret cones (`anthracite`); the palaces
  on the Bosphorus share one warm stone (`travertine`) and a pale roof (`granite`), Topkapı's roofs included;
  the stadiums carry their clubs' seat colours; both Bosphorus bridges show from zoom 14, the map's road below
  it. MOY on 10 December 2026, shown each beside its photograph and on the map by day and at night, one area
  at a time, and told where each falls short:
  - Sultanahmet (Hagia Sophia, the Blue Mosque, the Hippodrome's obelisks, Hagia Irene, Little Hagia Sophia;
    Hagia Sophia paler and smoother than the real one, the obelisks small at true size, Hagia Irene's dome
    shallow): "Yes, sign off".
  - Topkapı's three (one grey-roofed mass by day, the gates' towers hard to pick out): "Yes, sign off".
  - Eminönü and Beyazıt (the New Mosque, the Spice Bazaar, Rüstem Pasha Mosque, Süleymaniye, Beyazıt Tower,
    the Grand Bazaar; told the bazaar read as a flat red-brown slab and asked whether to sign off the five and
    send it back for a roof rework): "Yes, rework bazaar".
  - Beyoğlu and Beşiktaş (Galata Tower, Galata Bridge, Taksim's Republic Monument, Dolmabahçe Palace, its
    clock tower and its mosque; the palace smooth under a plain grey roof, the monument's figures small):
    "signed off".
  - The Bosphorus (Çırağan Palace, Ortaköy Mosque, the Bosphorus Bridge, Beylerbeyi Palace, Rumeli Fortress,
    the Fatih Sultan Mehmet Bridge; the bridges thin lines at that zoom, Çırağan plain, the fortress's towers
    plainer): "Yes, sign off".
  - The Asian side and the stadiums (the Maiden's Tower, Haydarpaşa Station, Çamlıca Mosque, Beşiktaş's,
    Fenerbahçe's and Galatasaray's stadiums; Galatasaray's roof dark and heavy, Çamlıca's minarets thin):
    "Yes, sign off".
- The Grand Bazaar is signed off as reworked: every covered street under its own ridged tile roof
  (`brick_red`, pitched steeper than the real one so it shades), `lead` valleys and gutters between. MOY on 10
  December 2026, shown it before and after beside the photographs, and told where it falls short (from far
  out still mostly a red patch, the pattern showing from about zoom 18; clean unbroken ridges; the gates
  small): "Yes, sign off".
- Süleymaniye has a second model, its outer complex: the guest house, the kitchens and the hospital, the four
  medreses with their shop range and the primary school, the darülhadis, the hamam and Sinan's tomb, each a
  court under rows of small `lead` domes in the mosque's stone; Istanbul's thirty-third. MOY on 10 December
  2026, told they were still the map's plain blocks and asked whether to build them: "Yes, build it"; shown
  the model with the mosque beside photographs, by day and at night, and told where it falls short (no
  monumental gates; no stepping down the hill; the medical school's later tiled ranges left as the map's
  blocks): "Yes, sign off".
- Ephesus is Turkey's fifth place, with seventeen models. MOY on 10 December 2026, asked whether it was being
  done: "Okay, if it's not too much work, we can edit. But also, there's so much stuff going on over there. How
  much of it can we capture actually? It's one of my favorite places." Shown the site as the map drew it (the
  ruins as plain grey blocks) and offered the standing monuments only, or those plus low ruin models in place of
  the grey blocks: "B, with ruins". The standing ten: the Library of Celsus with the Gate of Mazeus and
  Mithridates, the Great Theatre, the Temple of Hadrian with the Baths of Varius behind it, Curetes Street's
  monuments, the Odeon with the Prytaneion, the Terrace Houses under their roof, and at Selçuk the Temple of
  Artemis, the Basilica of St John, Ayasuluk Castle and İsa Bey Mosque. The seven low ruins: the Stadium, the
  Gymnasium of Vedius, the Theatre Gymnasium, the Commercial Agora, the State Agora with its baths, the East
  Gymnasium with the Magnesian Gate, and the Church of Mary. A ruin is built as it stands today, not
  reconstructed.
- Each Ephesus ruin keeps its pale stone floor slab. MOY on 10 December 2026, shown the slabs reading as paved
  patches where the site is grass and earth, and offered keeping them, a grass-coloured slab, or no slab with
  the map's own ground showing: "A, keep the slabs".
- Ephesus's twenty-one are signed off: the seventeen and four clusters of lesser ruins (the upper ruins with
  the Temple of Domitian, the harbour ruins with the Harbour Baths, the north ruins with the fountain house,
  and Ayasuluk's with the İsa Bey Hamam). The site is one warm stone (`honey`) and one red-brown brick
  (`brick_red`); İsa Bey Mosque keeps its white marble. MOY on 10 December 2026, shown each beside its
  photograph and on the map by day and at night, a part of the site at a time, and told where each falls
  short:
  - The lower site (the Library read cool grey-white by day where the real stone is warm honey; the Harbour
    Baths a smooth block; the gymnasiums and the stadium clean floor plans of low walls), asked whether to
    sign it off and warm the Library's stone: "Yes, warm Library".
  - The upper site (the Temple of Hadrian and the Fountain of Trajan in the same cold stone; the East
    Gymnasium a smooth block on a large slab; the carving simplified), asked whether to sign it off and warm
    all of Ephesus's marble to match the Library: "Yes, warm all".
  - Selçuk (the Temple of Artemis one column on a large pale slab; the hamam's domes smooth and whole; the
    Basilica small): "Yes, sign off".
- A place label stays where Overture puts it, also where that is the wrong ruin. MOY on 10 December 2026, told
  of three at Ephesus ("Ephesus Ancient Greek Stadium" inside the Great Theatre, "Domitian Tapınağı" beside
  the Temple of Hadrian, "Efes Deneyimi Müzesi" at the Temple of Artemis) and that correcting them means a
  list of our own to maintain with every release: "Yes, leave them".
- Ukraine's landmark cities are Kyiv, Lviv, Odesa, Kharkiv and Chernivtsi. MOY on 10 December 2026, asked to
  approve Kyiv, Lviv, Odesa and Kharkiv (Dnipro left out): "let's add chernivski too" (taken as Chernivtsi).
- Ukraine has fifty-three models in five cities. MOY on 10 December 2026, shown the list per city with the
  rest held: "Yes, approve". Kyiv sixteen places, twenty-one models: St Sophia Cathedral and its bell tower;
  the Pechersk Lavra's Great Bell Tower, Dormition Cathedral, Refectory church and Trinity Gate church; the
  Motherland Monument; St Michael's Golden-Domed Monastery and its bell tower; the Independence Monument;
  St Andrew's Church; the Golden Gate; St Volodymyr's Cathedral; St Nicholas Church; the National Opera;
  Mariinskyi Palace; the university's red building; the House with Chimeras; the Arch of Freedom; the
  Olimpiyskiy stadium; the TV tower. Lviv nine places, ten models: the Town Hall, the Opera, the Latin
  Cathedral and the Boim Chapel, St George's Cathedral, the Dormition Church with the Korniakt Tower, the
  Dominican Church, Sts Olha and Elizabeth, the Bernardine Church, the Armenian Cathedral. Odesa eight: the
  Opera, the Potemkin Stairs with the Duke's statue, the Transfiguration Cathedral, Vorontsov Palace with its
  colonnade, the City Hall, the Passage, the railway station, the Philharmonic. Kharkiv eight: Derzhprom,
  Karazin University, the Annunciation Cathedral, the Dormition Cathedral's bell tower, Pokrovsky Monastery,
  the Mirror Stream, the opera, the railway station. Chernivtsi six: the university (the Metropolitans'
  Residence), the theatre, the Town Hall, the Holy Spirit Cathedral, St Nicholas Cathedral, the Armenian
  Church. Held, among others: the Verkhovna Rada, Kyiv's station, Lviv's High Castle (a hill on a flat map),
  the stadiums of Lviv, Odesa and Kharkiv, Kharkiv's regional administration.
- A place damaged in the war is built whole, as it stood before the damage. MOY on 10 December 2026, told of
  seven on Ukraine's list hit since 2022 (Derzhprom, Karazin University and the station in Kharkiv, the
  Bernardine monastery in Lviv, Vorontsov Palace and the Philharmonic in Odesa, the Kyiv Opera) and offered
  whole or as they stand today: "A, build whole". A deliberate change is built as it is now: the Motherland
  Monument carries the trident, the Arch of Freedom is without its removed sculptures.
- Kyiv's twenty-one are signed off. MOY on 11 December 2026, shown four sheets (each model beside a photograph,
  in the map by day and by night) and told where each fell short:
  - Old Kyiv's churches: St Sophia, its bell tower, St Michael's, its bell tower, St Andrew's (the bell
    tower's dome rounder and its mint paler than the real one, St Michael's bell tower a plain blue block at
    its foot, St Andrew's on a flat brown podium, no painted detail on the walls): "Yes, sign off".
  - The Lavra and the Motherland: the Dormition Cathedral, the Great Bell Tower, the Refectory, the Trinity
    Gate, the Motherland Monument (the gate's front plain ochre without its painted saints, the Dormition
    without its gilt ornament and built whole, the Motherland's face smooth): "signed off".
  - The centre: the Golden Gate, the Opera, St Volodymyr's, the Red University, St Nicholas, the Independence
    Monument (the gate's timber one brown block, the opera's griffins too small, the university's black
    capitals too small, the monument's figure dark bronze with gold details): "Yes, sign off".
  - Mariinskyi Palace, the House with Chimeras, the Arch of Freedom, the Olimpiyskiy stadium, the TV tower
    (the chimeras read as lumps until close, the arch pale and smooth, the palace mostly grey roofs from the
    map's tilt, the tower's lattice coarse): "Yes, sign off".
- Lviv's ten are signed off. MOY on 11 December 2026, shown three sheets and told where each fell short:
  - Round Rynok Square: the Town Hall, the Latin Cathedral, the Boim Chapel, the Armenian Cathedral (the
    chapel's carved front a dark block and a speck at the usual view, the Armenian Cathedral small and read
    from the north only, the Latin Cathedral's walls flat): "Yes, sign off".
  - The Dormition Church with the Korniakt Tower, the Dominican Church, the Bernardine Church with its
    belfry (the Dormition's body one dark block, the Dominican's front far simpler, the belfry's roof dark
    where the real one is pale): "Yes, sign off".
  - The Opera, St George's Cathedral, Sts Olha and Elizabeth (St George's pale yellow throughout and its
    stair a smooth slab, Olha and Elizabeth's front far less carved, the opera's sculpture thin): "Yes,
    sign off".
- Odesa's seven are signed off. MOY on 11 December 2026, shown two sheets:
  - The Opera, the City Hall, Vorontsov Palace (the opera's sculpture plain white masses, the palace mostly
    roof from the map's tilt with a dark skylight): "Yes, sign off". The Potemkin Stairs on the same sheet,
    laid flat: "stairs look broken, what can we do?".
  - The Transfiguration Cathedral, the Passage, the railway station, the Philharmonic (the Passage plainer
    and without its rooftop lettering, the Philharmonic's brick one colour and its roofs a guess, the
    station's track side generic): "Yes, sign off".
- Kharkiv's eight are signed off. MOY on 11 December 2026, shown two sheets and told where each fell short:
  - Derzhprom, Karazin University, the Opera, the Mirror Stream (the opera mostly flat roof from the map's
    tilt, the Mirror Stream a speck at the usual view and squatter than the real one with its water curtain
    left out, Derzhprom whiter than its concrete, the university's clocks left out): "Yes, sign off".
  - The Annunciation Cathedral, the Dormition Cathedral, the Pokrovsky Monastery, the railway station (the
    Pokrovsky cathedral sky-blue as painted since 2019, the Annunciation's stripes three times bolder than
    the real courses, the Dormition white in a pale city, the station's colonnade thin): "Yes, sign off".
- Chernivtsi's six are signed off. MOY on 11 December 2026, shown two sheets and told where each fell short:
  - The University, the theatre, the Town Hall (the university's tile patterns bolder and more regular than
    the real ones, the theatre's sculpture plain and Kobylianska's statue left out, the Town Hall's roof a
    brighter blue and its tower 46 m by measure where 50 m is published): "Yes, sign off".
  - The Holy Spirit Cathedral, St Nicholas Cathedral, the Armenian Church (the Holy Spirit built cream as
    repainted, pink before; St Nicholas's twisted drums showing their twist only zoomed in; the Armenian
    Church's brick a touch orange and its heights read from photographs): "Yes, sign off".
- The Potemkin Stairs are not a model, and the Duke's statue with them: Ukraine has fifty-two. The real stair
  climbs 27 m and the map's ground is flat; laid flat it read as a ladder. MOY on 11 December 2026, shown it
  flat with light landings and rising to 6, 9 and 13 m, first chose "Rising to 9 m", then asked "what if we
  dropped this one?"; offered the Duke alone, dropping both, or the 9 m stair: "Drop both".
- The rain tree is about 19 m wide and 12 m tall. It was 27 m by 17 m, true to a mature tree, but in a test city
  with the tropical mix its crowns stood over three-storey buildings and covered streets and roofs. MOY on 9
  December 2026, asked whether to shrink it to about 19 m wide and 12 m tall: "sure".
- `stars`, required: a colour name or `"hidden"`. The stars are generated, not a catalogue.
- `[atmosphere]`, required, with both entries: `colour`, and `width`, the glow inside the globe's edge as a
  fraction of its radius, 0 to 0.25.
- `[layer.relief]`: `strength`, 0 to 1, where 0 draws nothing; `depth`, a colour name, the tint the seabed takes
  with depth. Both required.
- Relief has no light of its own: it is lit by `[light]`. It brightens slopes facing the light and darkens those
  facing away.
- A relief layer is a ground layer. It shades every fill drawn before it and nothing drawn after it, so the style
  places it under roads, borders and labels.
- `[haze]`, required, with both entries: `colour`, a colour name, the colour far-away ground, buildings and the
  look's models fade toward; `strength`, 0 to 1, how much of it the far edge of a view at the most tilt takes. A
  less tilted view takes less, and an untilted one none. Decided by MOY on 8 December 2026, asked whether to add "a
  haze that fades far-away ground and buildings toward the sky colour, with its colour and strength set in the
  look for day and night": "Yes, add haze".
  On 9 December 2026, shown the Colosseum at night with the haze off, at half, as it is and at one and a half
  times, which are hard to tell apart, MOY on leaving the night haze as it is: "Yes, leave it".
- Labels, icons, pins and the app's markers take no haze. Where the haze starts is fixed in the renderer. Haze has
  its own colour name. The main session's rules, told to MOY.
- `[clouds]`, optional, with both entries: `colour`, a colour name; `strength`, 0 to 1 by zoom. Still clouds
  drawn over the globe from noise: over every fill and relief layer, under every line, label and pin. They cost
  nothing where the strength is 0, and a look without the section draws as before. MOY on 9 December 2026, shown
  a prototype at four distances next to a photograph of Earth and Apple's globe, which has none, and asked whether
  to keep them for the far-out view only: "Okay, yeah. On the far out, I think it looks nicer". The example look
  shows them in full to zoom 2.5 and not at all from zoom 3.5.
- The clouds are drawn once, not every frame. Measured on MOY's iPhone 15 Pro Max on 9 December 2026, the far-out
  globe with clouds ran at 49 frames per second where every city view ran at 103 to 120. Offered "draw the clouds
  once when the map loads, then read that picture each frame", MOY: "Yeah, we can make this."
