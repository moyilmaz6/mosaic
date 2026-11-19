# NOTES

Agent claimed, so talk to the owner before taking each as a fact.

(M) = measured in the main session, (A) = reported by an agent, (D) = derived, not measured.

## Known inefficiencies

### Bake
1. Wall time is set by disk reads: about 283,000 major page faults, about 4.5 GB, per Turkey bake. 16-20 s wall at about 80 CPU s; 11.5 s when memory was free. (M)
2. Peak memory 5.6 GB for a Turkey bake. What holds it is not broken down. (M)
3. Buildings at zooms 14-15: 38 of 139 thread-seconds, 27% of the bake. About 49 M buildings take the common path; every ring gets a validity check, about 4 CPU s. (M, A)
4. Union: 34 of 139 thread-seconds, 25%. 160 ns per output vertex at zoom 15, rising to 760 ns at zoom 9. (M, A)
5. Merged features cost more than the 3 µs budget: earth 133 µs, landcover 45, landuse 18, water 3.8. Figures predate the last two optimizations. (A)
6. 0.73 M shapes on Turkey still take the slow full-detail path, mostly rivers and lakes whose box covers the tile. (M)
7. A zoom 14 tile reads 4.0 whole zoom-13 cells, a zoom 15 tile 2.36. (A)
8. 21.7 M of 24.7 M units at zooms 14-15 are empty. (A)
9. Road strokes: about 3.8 CPU s at zooms 14-15; lines 9.1 thread-seconds in total. (A, M)
10. Writing the archive (join) runs on one core: 1.75-2.2 s on Turkey. (M)
11. 229 M pieces tested for 60 M used; 42 M blocks tested for 6.4 M opened. Costs under 1% of CPU. (M, A)
12. Box lookup is a binary search per feature run; finding is 10.6% of task time. (A)
13. Low zooms 0-9: under 1 s on Turkey; not measured at planet size. (M)
14. Interior index is rebuilt on every bake, not stored. At planet size about 450 MB, 1.5 GB peak while building. (D)
15. `PieceIndex::new` needs 1.5-3 GB transient at planet size. (D)

### Ingest
16. Shared-border and line datasets are held fully in memory. Turkey peak 4.0 GB. Per-vertex memory estimates (72 and 136 bytes) were measured on Paris only. (M, A)
17. Paris ingest wall time is dominated by writing one 179 MB buildings shard. (A)
18. Mapping a place costs 0.62 µs against a 0.4 µs budget. (A)
19. Strokes cost 174 ns per line vertex on Turkey. (M)

### Store
20. 6.5 GB for Turkey: 34.9 M features, 246 M vertices. About 150x for the planet. (M)
21. A place takes about 410 bytes, 306 of them attribute text. (A)
22. `taxonomy.primary` is stored twice for places. (A)
23. Strings are not shared within a shard. (A)
24. A point is stored through the same feature, part, piece and vertex rows as a polygon. (A)
25. Shards overlap in space: 175 of 190 building shard pairs on Turkey. (A)
26. Junction vertices are kept at every zoom: landuse bytes +2.4% overall, +12% at zoom 10. (A)

### Archive
27. Feature ids cost about 8 bytes each: +29% on Paris, +26% on Turkey. (M)

### Measuring
28. Phase timers are sampled: the same bake reads 139-180 thread-seconds from run to run. (M)
29. Wall time for the same build varies 11.5-20 s between days. (M)

### Unused
30. Settings with no effect: `limits.point_quota`, `point_grid_px`, `thinning_ceiling`, `point_rank`, `low_levels`. (A)
31. Workspace dependencies not used: `i_overlay`, `mlt-core`. (A)
