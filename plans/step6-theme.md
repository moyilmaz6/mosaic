# Step 6, T1: the theme

Track T1 of `plans/step6-finish.md`: the palette, the type and the icons against Apple's captures, band by band, by
day and by night. Owns `examples/look/style.toml` and `tools/look/make.swift`. Drawn with the renderer copy
`work/step6/theme/mosaic`; views in `work/step6/theme/views.sh`; stills in `work/step6/theme/before/` and `after/`.

## Apple's captures, read once

Measured as the mean of a 9 by 9 patch (`work/step6/theme/m.sh`); label ink as the darkest 3% of a box round the text
and halo as the lightest 3% (`ink.sh`). JPEG blur makes thin ink read lighter than it is.

| Capture | What it is | Measured |
| --- | --- | --- |
| a01 | Night globe, North America, about zoom 1.5 | deep sea 030E27 to 091337; shelf 101A3F; land 466C5A, 416659, east 325E59; Alaska snow 4F617F; Greenland 63708D; limb 202F4B, thin; space 000000. Cities white, a small white ring; NORTH AMERICA grey-lilac spaced capitals; ocean names dim blue, no halo |
| a02 | Night globe limb, Gulf coast | The limb: a thin pale blue band, the shelf a lighter navy band |
| a03 | Night continent, west US, about zoom 4 | deep 020F2F; shelf 142251; land 576C66, 416C5B; desert 5F776C; coast navy 192559. UNITED STATES lilac-grey B0A9B0 on a dark halo; city white E5EDFD on halo 020A20 |
| a04 | Night, west US, about zoom 5 | deep 020D2C; shelf 0F173A; land 396960, 366560; desert 647160 to 727762 (grey olive, not brown); forest 306768 |
| a05 | Night, California, about zoom 6.5 | deep 020D2D; coast 111C43; forest 306668; valley 2D6562; basin 477261; desert 777963; lake 3A4372; CALIFORNIA grey-lilac A4A5AD |
| a06 | Night, Pacifica, about zoom 12 | sea 1B2A63, 1D2E6A; hills 37655C, 3C6D62 (teal with relief); urban 3A465C, 404D60; roads light grey-blue; city names white on navy halo |
| a07 | Night, SF waterfront, about zoom 14 | bay 213071, 1B2A63; ground 455266, 495669; streets 5A607E; park 265A59; island green 305759; picture badges with a white ring; points of interest pastel: pink CFA4CC, yellow E9E4B8, blue 88A7D2, district names CCDAE9 |
| a08 | Night, SF, about zoom 15, slight tilt | bay 1B265C; ground 3D4D66; roofs 344054 to 57657C; park 567C6A; pastel purple AA9AD3, green A6D2AD |
| a09 | Night, Ferry Building, about zoom 16, tilted | bay 1D2D68; ground 455672; roofs 34465F, walls 33435C; discs: orange 875434, purple 664E89, blue 385A94, green 41623F (blurred); text purple B79DE3, orange E0B690, green A5D9AC, blue 8CB1E8 |
| a10 | Night, Ferry Building, about zoom 17, tilted | bay 1B2A63; roof 415370; wall 3D4E6A; ground 285254 (lawn); road 2E3440 (darker than ground) |
| a11, a12 | Night close-ups, zoom 18 | Orange discs with white glyphs, cream-white text with a dark halo; trees teal |
| a13, a14 | Night, Ferry Building, zoom 18 | bay 1B2D6D; roof 415068; ground 3F5262; road 2F3541; park 2C5257; wall 3D5163 |
| a15 | Day globe, North America, about zoom 1.5 | deep 4597E9, 4596E3; open sea 489DEE; shelf 489FE7; coast 4499DF; land 99BA92 (Canada), AAC780 (plains), 9CB875 (east); desert E0DDA9; Mexico A7CA7C; Greenland CBCBCF; limb 83A2B7, thin; space 000000. NORTH AMERICA mauve-grey, ocean names blue 276BB2 on no halo |
| a16 | Day continent, zoom 3 to 4 | deep 4799E8; shelf 4DA5EB; coast 5AAAE7; gulf 408BC7; land B1CC86, AECA90, 9EBB7E; desert C7D19F, DBE3AB; Alaska BDD9A0. Countries mauve, cities near-black, small ring dots |
| a17 | Day, California, about zoom 7 | deep 479DE8; near coast 49A1E9 to 4BA3EB (the sea stays saturated to the shore); forest C0E4AD; Coast Ranges BCDD9A; valley C9EAA9, CFE6B2; Sierra BBD79F; Great Basin E9EEC7; Bay Area urban D2DED6. CALIFORNIA light mauve; relief faint |
| a18 | Day, San Francisco, about zoom 12 | bay 89CCF7, 9DD7F5; ocean 8DD0F7; urban DFE2E0, EDF0E6; Golden Gate Park BAD5B9; hills D4EBB3; Presidio C5DFAE; roads white F0F1E9; city 303130 on halo FDFEFB; districts 818282 grey spaced capitals; no yellow roads |
| a19 | Day, SF downtown, about zoom 15.5, slight tilt | bay 8CCDF3; ground DAD9DA, CFCECD; roofs D9D8D8, CBCCCC; walls C5C4C3; park CAE2AD; road E6E6E5; minor DADADC; districts 70706F; points of interest in many hues (pink museum, purple hotel, orange food, blue transit, green park, grey building) |
| a20 | Day, Ferry Building, about zoom 17, tilted | bay 90CEF3; road D7D9D6; park BADD92; roof CDC8C4; tower roof B7BABE, wall B0B1B5; discs orange E6AC7C, purple B190D8, green 94CC92; labels in the disc's colour, a thin white halo |
| a21 | Day close-up, zoom 18 | bay 97D2F0; ground E3DCD4; park C8E5A3; sidewalk EDECE8; disc orange F4C39A (blurred) |

## Ours before, measured

The "before" stills are `work/step6/theme/before/<view>_<d|n>.jpg`, 1440 by 900 pixels at scale 2 (720 by 450
points).

| View | Day | Night |
| --- | --- | --- |
| Globe `-112,38,1.5` | deep 4896E0; shelf 59A2E6; plains CEE0A3; east A4CB8B; desert C9D8AC; Mexico D3DDA9; Greenland F0F4F7; limb 96AECE | deep 071230; shelf 0C183D; plains 375B4B; east 274E49; desert 38534E; Mexico 465842 (brown); Greenland 8D9AAA; limb 304672 |
| Globe `10,45,2.6` | Atlantic 529BE1; Mediterranean 5EA6E9; North Sea shelf 8FCDF2 (pale, a wide glow round every coast); Sahara DAD1B2 (beige) | Atlantic 0A1637; shelf 1B2B66; Sahara 554F41 (brown) |
| Continent `-105,40,3.5` | deep 4795DF; coast band pale; plains C3DFA5; NW forest A1BD92 | plains 2E5B54; Colorado Plateau red-brown |
| California `-121,38.3,6.5` | deep 4997E1; coast band 8DCBF2 (a pale stripe 60 px wide); forest AAD391; Sierra AFD895; valley C7E3A9, D5E3A5; barren D6CDAF (beige) | forest 29514C; valley 305D57, 3B5C47; barren 534D3F (brown) |
| Lazio `12.6,41.9,8.5` | sea 6EB1E8; coast 91CEF3; hills B0CD96; motorways orange | sea 121F4C; coast 1C2C68; motorways brown |
| Rome `12.48,41.89,12` | ground E8EBE5; park C0DFA3; Tiber 8fcbf0; motorway F6C96E on orange edge | ground 36455A; park 2C5449; motorway 8A6A3C brown |
| Centro `15` | ground E8EAE5; roof D0D4D9; road D7DBDF; religious E2D9CA | ground 36455A; roof 495A75 to 4B5E7C (blue-lilac); religious 615C70 |
| Tilted `16, 60°` | roof E4E5E7; wall ADB4BE; ground BFC0C3 | roof 566A8D; wall 44566E; ground 454D62 |

## Diagnosis

| # | What reads worse than Apple's | Why | Bands |
| --- | --- | --- | --- |
| D1 | A pale cyan glow round every coast at globe, continent and region zooms; the North Sea, Adriatic and Gulf all pale | The ocean fill is the city's light water (92CFF3) at every zoom and only depth darkens it (half at 700 m), so every shelf shows the city colour. Apple's sea stays saturated to the shore (4BA3EB) until about zoom 10 | globe to region |
| D2 | Land cover blotchy at regions: dark forest patches on pale grass and beige barren | Forest A8CF8E against crop D5E4A5 and barren D8CFB1: lightness steps 3 to 4 times Apple's (forest C0E4AD against valley CFE6B2), and the barren hue is beige | region, continent |
| D3 | Deserts beige by day and brown by night | cover_barren D8CFB1 day, 544E41 night. Apple: pale yellow-green E9EEC7 day, grey olive 727762 night | globe to region |
| D4 | Night land dull and dark against Apple's teal | Night land and cover about 10 units darker and greener-grey than Apple's 416C5B; snow and Greenland too bright (8E9BAB against 4F617F) | globe to region |
| D5 | Relief heavy and grey on the California hills | strength 0.42 at zoom 6 to 7; Apple's relief at a17 is faint | region |
| D6 | Pink points of interest dominate the city | Sights, museums and theatres share magenta C2417D; Rome's sights are most points of interest. Apple's colours vary by kind and sights are not pink | streets, tilted |
| D7 | The sight icon and the landmark icon are both a column that reads as a letter I; the worship dome reads as a bell | Shared `glyphColumn`; the dome's base slabs and spike make a bell | streets, tilted |
| D8 | Landmark discs vanish by night | A fixed dark disc 45434D on night ground 36455A; icons can only be tinted to one flat colour, so a badge cannot change by night | streets, tilted night |
| D9 | Landmark names heavy: 4 to 5 lines of bold capitals | wrap 8 em at size 9 to 11 bold upper case | streets, tilted |
| D10 | Night buildings blue-lilac and brighter than the ground | roof 566A8D, wall 5D7490 against ground 364559. Apple: roofs 344054 to 415370, about the ground's tone | streets, tilted night |
| D11 | Motorways loud: saturated orange by day, brown by night | F6C96E on D9A54F; night 8A6A3C. Apple draws no yellow road in a18 or a19 and light grey-blue roads at night | region to streets |
| D12 | Place names and dots heavy | Solid 7 point black dots and 5-point black stars beside every city; Noto Sans Bold is heavier and wider than Apple's SF. Apple uses small rings | globe to region |
| D13 | Country, continent and state names too saturated | label_country 8B4F8A plum. Apple's are mauve-grey, lighter (country ink about 7D7273 blurred, state lighter still) | globe to region |
| D14 | Ocean and sea names washed out by a pale halo | halo_water C4E6F9 makes a light blur on the blue sea. Apple's ocean names are a darker blue with no visible halo | globe to region |
| D15 | Night halos grey-blue rather than the dark navy Apple uses | halo 232D3D; Apple's is about 020A20 to 0F1A2E | every band at night |

Measured as fine and kept: deep ocean by day (4896E0 against 4597E9) and by night (071230 against 030E27 to 020F2F);
city water by day (8FCBF0 against 89CCF7) and by night (1C2C68 against 1B2A63); city ground by day (E9ECE6 against
DFE2E0 to EDF0E6); day roofs.

## Proposed values

| Fix | Day | Night |
| --- | --- | --- |
| D1 | New `ocean_low` 58A8EA for sea, lakes, rivers and the bare globe to zoom 8, to `ocean` 8ECDF4 at 11; `deep` retuned so deep water lands on 4597E9 | `ocean_low` 15245A, `ocean` 1C2C68; `deep` so deep water lands on 030E2C |
| D2 | cover: trees BCDDA0, shrub C9E0AA, grass C6E4AB, crop D0E7B0, urban D3DED3; landcover forest B7DA9E, grass C4E2A8, shrub C8DFA9 | trees 2F6462, shrub 3E675C, grass 3D6A5E, crop 446D5D, urban 3B4B5E |
| D3 | barren E2E6BC; sand E6E6C2 | barren 66705E; sand 5A5F56 |
| D4 | land C4E2A8 | land 3B665B; snow 5F6F8A |
| D5 | relief strength 0.5 at 0 to 0.3 at 6, 0.15 at 9 | same |
| D6 | sight a taupe disc 8C7A6B and text 76675B; museum and theatre keep a lighter pink D4528F; worship grey; education an amber brown | pastel text: pink E6A6CB, taupe CDBFB2 |
| D7 | landmark: a temple (pediment, columns, base); sight: a camera; worship: a dome with a drum and a cross | |
| D8 | landmark disc slate 535A6B with a white ring 1.5 points | same disc, the ring reads on night ground |
| D9 | landmark size 8.5 to 10, wrap 12 em | |
| D10 | | roof 44536C, wall 3F4E67 |
| D11 | motorway FADFA0 on E3BA6E; trunk FCEBC4 on E6CC95 | motorway 8B8577 on 3B3D46; trunk 75736E on 353842 |
| D12 | dots as rings, 6, 5 and 4.5 points; capital a ring with a centre dot; city_1 and capital 0.5 to 1 point smaller across zooms | same icons, tinted white |
| D13 | country 8A6A88; region 9A8A9E | country C9AFCB; region A99DB0 |
| D14 | water names 2C6FB5 on a halo of the water's own colour | 8EA6D6 on the night water |
| D15 | halo F7F8F8 at 1.25 points | halo 101A2C |

## What was built

Built on 29 November 2026 in `examples/look/style.toml` and `tools/look/make.swift` only; the style keeps every kind
of entry it had (new colour names and stops only), so `crates/mosaic/src/style.rs` needs no change. No `priority`
changed. All 12 views of `work/step6/theme/views.sh` shoot by day and night without error (24 stills in
`work/step6/theme/after/`). The originals are kept as `work/step6/theme/style.before.toml` and `make.before.swift`.

### Colours, before and after

| Name | Day | Night |
| --- | --- | --- |
| abyss | 4795E0 → 4597E9 | 07122F |
| ground | E9ECE6 | 364559 → 3C4A61 |
| deep | 81B8EB → CDE6FE | 77867D → 628988 |
| land | C3DBA5 → C4E2A8 | 2F6062 → 3B665B |
| land_far | new, A9C98A | new, 406A5C |
| forest, grass, wetland, sand, shrub | B2D39A, C4DFA6, B8D9C0, EBE5C9, C9DBA6 → B7DA9E, C4E2A8, BCDDC6, E8E7C6, C8DFA9 | 2B4A45, 30504A, 2B4A50, 4A4A48, 33514A → 2A5752, 33594F, 2C5357, 565A54, 36574F |
| park, cemetery, recreation, golf, protected | BFE0A2, CFE0C4, C6E3B0, BFE2A8, C7E2B0 → C0E1A4, CFE2C6, C6E4B2, BFE3AA, C7E3B2 | 2D5448, 34504A, 30554A, 2F5649, 2E5248 → 28554F, 33534F, 2C584F, 2B5A4F, 2B564F |
| plaza | E3E5E8 | 3E4B5E → 46536A |
| ocean, river, lake | 92CFF3, 8FCBF0, 92CEF2 → 8ECDF4 | 1C2C68, 1E2F6C, 1D2E6A → 1C2C68 |
| ocean_low | new, 58A8EA | new, 15245A |
| motorway, edge, tunnel | F6C96E, D9A54F, F9E2B4 → FADFA0, E3BA6E, FBEBC9 | 8A6A3C, 5A4426, 5A4A33 → 8B8577, 3B3D46, 5F5C57 |
| trunk, edge, tunnel | F9D98C, DDB565, FBE8C2 → FCEBC4, E6CC95, FDF2DA | 7A6443, 4F412C, 4C4234 → 75736E, 353842, 55544F |
| road, road_edge, minor | unchanged | 56627A, 2C3546, 4B566C → 5C6782, 2E374A, 535D76 |
| path | AAB0B8 → BCC1C8 | 6A7489 → 65708A |
| label_country, label_region | 8B4F8A, 8F7896 → 8A6A88, 9A8A9E | D7A6D6, B3A0B8 → C9AFCB, A99DB0 |
| label_city, label_town | 1F1F24, 3E3E46 → 222327, 3F4047 | F4F3F0, D9D8D4 → EEF1F8, D6DAE3 |
| label_district, label_hood | 6A6670, 85818B → 75737A, 8A8790 | B9B5BE, A39FA8 → BAC1CF, 9DA3B1 |
| label_water | 4F7FA8 → 1A5594 | 7DA5C6 → 8EA6D6 |
| label_park, label_peak, label_road | 4A7A40, 73604C, 55575C → 4A7F45, 7E6B58, 66686D | 8BB581, BDA993, B9BBC0 → 8DBF8A, BFAE9A, B3B7C2 |
| poi_culture | C2417D | F08FBE → E9A2C8 |
| poi_sight | new, 7A6A5C (sights were poi_culture) | new, D2C3B4 |
| poi_worship, poi_transit, poi_health | unchanged | BDBBC6, 82B4FF, FF928A → C3C1CC, 8CB4F5, FF9A92 |
| poi_education | 8B6A49 → 9A6A3A | CFAE8A → DDB58A |
| halo, halo_water | F7F8F8; C4E6F9 → B4DEF8 | 232D3D → 121B2C; 1C2C68 |
| building_roof, building_wall | unchanged | 566A8D, 5D7490 → 46556F, 44536C |
| religious_roof, religious_wall | E3D9CA, DDD2C3 → E2DCD3, DAD3C9 | 625C70, 544E62 → 4F5470, 4A4F69 |
| cover_trees, shrub, grass, crop, urban, barren, snow | A8CF8E, CBD8A2, C4DFA6, D5E4A5, CFDCC4, D8CFB1, F2F6F9 → BCDDA0, C9E0AA, C6E4AB, D0E7B0, D3DED3, E2E6BC, F4F7FA | 28504A, 41563F, 2F5B55, 3B5C46, 375255, 544E41, 8E9BAB → 2F6462, 3E675C, 3D6A5E, 446D5D, 3B4B5E, 66705E, 5F6F8A |
| cover_*_far (trees, shrub, grass, crop, urban, barren) | new: 98BE84, ADC68E, A9C985, B3CF8C, B9C4B4, DCDBA9 | new: 34695F, 436B5D, 436E5E, 4A705D, 404F5F, 6A735F |

### Other values

| Entry | Before | After |
| --- | --- | --- |
| `globe` | `"ocean"` | `[[8, "ocean_low"], [11, "ocean"]]` |
| water fills (ocean, river, stream, lake, reservoir, canal, pond, water) | one colour | `[[8, "ocean_low"], [11, "ocean"]]` |
| earth `land` | `[[9, land], [11, ground]]` | `[[3, land_far], [6, land], [9, land], [11, ground]]` |
| cover trees to barren | `[[7, cover_x], [9, land], [11, ground]]` | `[[3, cover_x_far], [6, cover_x], [7, cover_x], [9, land], [11, ground]]` |
| relief strength | 0.55 at 0, 0.5 at 4, 0.42 at 6, 0.2 at 9, 0 at 12 | 0.55, 0.45, 0.32, 0.15, 0 |
| every label outline | 1.5 points | 1.25 points |
| water label outlines | `halo_water` | `[[8, "ocean_low"], [11, "halo_water"]]`: no visible halo on the open sea |
| country size | 9 at 2.5, 10 at 3, 12 at 5, 13 at 7 | 8.5, 9, 10.5, 12 |
| capital size | 11 at 2, 13 at 5, 16 at 8, 20 at 11, 22 at 13.9 | 10.5, 12, 15, 19, 21 |
| city_1 size | 10 at 1, 11 at 3, 12 at 5, 15 at 8, 19 at 11, 22 at 14 | 9.5, 10.5, 11.5, 14.5, 18.5, 21 |
| city_2 size | 9.5 at 3, 10 at 5, 12 at 7, 14 at 10, 16 at 13 | 9, 9.5, 11.5, 13.5, 15.5 |
| landmark | size 9 at 14 to 11 at 17, wrap 8 em | 8.5 to 10, wrap 12 em |
| points of interest | size 10 at 14 to 11.5 at 17 | 9.5 to 11 |
| `poi_sight` colour | `poi_culture` | `poi_sight` |

### Icons (`tools/look/make.swift`)

| Icon | Before | After |
| --- | --- | --- |
| dot_1, dot_2, dot_3 | solid discs 7, 6, 5 points | rings 6.5, 5.5, 4.6 points, strokes 1.5, 1.35, 1.2; the map shows through |
| capital | a 15-point five-pointed star | a 10-point canvas: a ring of 8 with a 2.8 dot |
| landmark | column glyph (read as "I") on 45434D | a temple (pediment, four columns, base) on slate 535A6B with a 1.5-point white ring, so it reads on night ground |
| poi_sight | the same column on pink C2417D | a camera on taupe 8F7B69 |
| poi_worship | dome on slabs (read as a bell) on 6C6A75 | a church: cross, dome on a drum, a wide body with an arched door, on 7A7884 |
| poi_museum, poi_theatre | C2417D | C9468A |
| poi_transit, poi_airport, poi_hospital, poi_university, park, peak | 2C6ED5, 2C6ED5, D1443C, 8B6A49, 4A7A40, 73604C | 2F74DD, 2F74DD, D9473F, A87342, 4E9A5A, 8A7158 |

### Each band against Apple's, after

| Band | Day | Night | Still worse than Apple's |
| --- | --- | --- | --- |
| Globe | deep 4597E9 (Apple 4597E9); shelf 499CEC (489FE7); plains AECB89 (AAC780); east 95BB81 (9CB875); ocean name ink 155493, no halo (276BB2, none) | deep 040F2D (030E27); plains 476E5C (416659); east 33675D (325E59); Greenland 5F6E89 (63708D) | Apple's land shows river valleys and finer cover; ours is the cover's patches. Our limb glow is wider and whiter (96AFD1 against 83A2B7); `[atmosphere]` sets only a colour and a width, and narrowing it below 0.06 was not tried against the night limb |
| Continent | deep 4597E9 (4799E8); coast 4698EA (5AAAE7); land AECD8A, 9DC188 (B1CC86, 9EBB7E); rings for dots | deep 030E2C (020F2F); land 426C5E, 33675F (416C5B, 396960) | Noto Sans Bold reads heavier and wider than Apple's SF at the same size; a SemiBold face would close it (see below) |
| Region | forest BEE0A3 (C0E4AD); valley C9E7AD (C9EAA9); barren E0E5BC (E9EEC7); deep 4698EA (479DE8); coast 57A8EA (4BA3EB) | forest 306663 (306668); valley 3E6B60 (2D6562); barren 646F5E (727762) | Our cover is coarse blobs with soft edges where Apple's follows terrain; relief still shows more grain on the Sierra than a17 |
| City | ground E9EBE6 (DFE2E0 to EDF0E6); park BFE1A4 (C5DFAE); water 8ECDF4 (89CCF7); motorways pale amber, no longer orange | ground 3B4A61 (3A465C to 455266); park 285550 (265A59); water 1C2C68 (1B2A63) | Apple keeps natural ground green at zoom 11 to 13 (hills D4EBB3); ours turns every unclassed area to `ground` grey from zoom 11, which follows the profile's classes |
| Streets | ground E8EAE5 (DAD9DA); sights taupe, museums and theatres pink, worship grey, landmarks slate with a temple | ground 3F4E66 (3D4D66); roofs 3E4C63 (344054 to 57657C) | Apple shows many kinds of place (food, hotels, shops) in many hues; Rome's tiles carry only culture, worship, transit, health and education, so ours is grey and pink |
| Tilted | roof E4E5E7, wall ADB4BE (CDC8C4, D0C7C5) | roof 45556F (415370), wall 313E51 (3D4E6A), ground 394259 (3F5262) | Apple's lit walls are warm (T2's renderer task); Apple's night streets at zoom 16 and closer are darker than the ground (2E3440 against 3F5262), ours lighter |

### What the style cannot reach

- **A medium or semibold face.** The look holds only Noto Sans Regular, Bold and Italic (`tools/look/fonts.txt`).
  Apple's place and point names are SF semibold, lighter and narrower than Noto Sans Bold, which is why ours still
  read heavier at the same size. Adding `NotoSans-SemiBold.ttf` to `tools/look/fonts.txt` and a `[fonts.semibold]`
  face would let the style move city, point-of-interest and district names to it. A supply-chain question for MOY
  (one more pinned file from the same source).
- **Badges by night.** An icon's `tint` replaces its whole colour, so a two-colour badge cannot change between day
  and night; the discs are mid-tones that read on both, and the landmark carries a white ring. A per-light icon (or a
  tint that keeps white) would need the renderer.
- **Natural ground at city zooms.** Areas without a land-cover or land-use class become `ground` from zoom 11; Apple
  keeps them green. Needs the profile to keep a natural-ground class to zoom 14, or a land-cover class there.
- **Night streets darker than the ground when close.** Possible in the style with a second road colour set by zoom
  stops; not done, because by day Apple keeps roads as light as the ground and the extra names would double the road
  colours. Brought to MOY as a choice.
- **Atmosphere at night.** The limb is one colour and width for both lights by name; a narrower night limb would need
  width to blend by light, which the style cannot say.
