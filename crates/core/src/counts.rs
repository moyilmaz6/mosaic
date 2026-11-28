use std::ops::{AddAssign, Index, IndexMut};

macro_rules! counters {
    ($($variant:ident => $name:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Counter {
            $($variant,)*
        }

        impl Counter {
            pub const ALL: [Counter; [$($name),*].len()] = [$(Counter::$variant),*];

            pub const fn name(self) -> &'static str {
                match self {
                    $(Counter::$variant => $name,)*
                }
            }
        }
    };
}

counters! {
    FeaturesRead => "features.read",
    FeaturesMapped => "features.mapped",
    PartsMapped => "parts.mapped",
    PolygonsMapped => "polygons.mapped",
    AreaExact => "area.exact",
    PiecesMapped => "pieces.mapped",
    PiecesCut => "pieces.cut",
    StaircaseEntries => "staircase.entries",
    InteriorNodes => "interior.nodes",
    SharedVertices => "shared.vertices",
    SharedSegments => "shared.segments",
    SharedJunctions => "shared.junctions",
    SharedRingsNoJunction => "shared.rings_no_junction",
    SharedMismatches => "shared.verify_mismatches",
    LinesRead => "lines.read",
    LinesDuplicates => "lines.duplicates",
    LineBoundaries => "lines.boundary_vertices",
    Strokes => "strokes",
    Ranges => "ranges",
    TuplesDistinct => "tuples.distinct",
    LineVerticesIn => "lines.vertices_in",
    LineVerticesStored => "lines.vertices_stored",
    LinePieces => "lines.pieces",
    LinesCut => "lines.cut",
    LineCuts => "lines.cuts",
    LineBorderEnds => "lines.border_ends",
    StrokesRejoined => "strokes.rejoined",
    VerticesRead => "vertices.read",
    VerticesStored => "vertices.stored",
    VerticesNeverKept => "vertices.never_kept",
    VerticesMapped => "vertices.mapped",
    ChunkBytes => "chunk.bytes",
    SourceBytesNetwork => "source.bytes.network",
    SourceBytesCache => "source.bytes.cache",
    CountryNone => "country.none",
    CountryDisputed => "country.disputed",
    HierarchyPreferred => "hierarchy.preferred",
    HierarchyUnknown => "hierarchy.unknown",
    DroppedBadId => "dropped.bad_id",
    DroppedBadGeometry => "dropped.bad_geometry",
    DroppedOtherKind => "dropped.other_kind",
    DroppedOutsideExtent => "dropped.outside_extent",
    DroppedDegenerate => "dropped.degenerate",
    DroppedFiltered => "dropped.filtered",
    DroppedDuplicateId => "dropped.duplicate_id",
    ShardsWritten => "shards.written",
    FeaturesWritten => "features.written",
    PartsWritten => "parts.written",
    PiecesWritten => "pieces.written",
    CellsWritten => "cells.written",
    VerticesWritten => "vertices.written",
    InteriorsWritten => "interiors.written",
    RangesWritten => "ranges.written",
    TuplesWritten => "tuples.written",
    BytesFeatures => "store.bytes.features",
    BytesRanges => "store.bytes.ranges",
    BytesTuples => "store.bytes.tuples",
    BytesParts => "store.bytes.parts",
    BytesPieces => "store.bytes.pieces",
    BytesVertices => "store.bytes.vertices",
    BytesAlong => "store.bytes.along",
    BytesAttributes => "store.bytes.attributes",
    BytesCells => "store.bytes.cells",
    BytesInteriors => "store.bytes.interiors",
    BytesOther => "store.bytes.other",
    BytesKeeps => "store.bytes.keeps",
    Tasks => "tasks",
    UnitsComputed => "units.computed",
    UnitsFill => "units.fill",
    UnitsEmpty => "units.empty",
    TilesWritten => "tiles.written",
    TilesRuns => "tiles.runs",
    FillsDistinct => "fills.distinct",
    BlocksTested => "blocks.tested",
    BlocksOpened => "blocks.opened",
    PiecesTested => "pieces.tested",
    PiecesHit => "pieces.hit",
    PathCommon => "path.common",
    PathGeneral => "path.general",
    PathSlow => "path.slow",
    PathSkippedFeatures => "path.skipped_features",
    PointsTested => "points.tested",
    PointsMatched => "points.matched",
    PointsDroppedGrid => "points.dropped_label_grid",
    DropClassRuns => "drops.class_runs",
    DropWhereEvals => "drops.where_evals",
    DropFeatureZoomEvals => "drops.feature_zoom_evals",
    PointsOut => "points.out",
    LinePiecesHit => "lines.pieces_hit",
    LineGapLookups => "lines.gap_lookups",
    LineChains => "lines.chains",
    LineSpansOut => "lines.spans_out",
    LineTuplesProjected => "lines.tuples_projected",
    LineVerticesOut => "lines.vertices_out",
    LinesDroppedSnap => "lines.dropped_snap",
    LinesJoined => "lines.joined",
    LinesDroppedShort => "lines.dropped_short",
    FeaturesOut => "features.out",
    IdCollisions => "ids.collisions",
    VerticesOut => "vertices.out",
    TrianglesOut => "triangles.out",
    FeaturesRepaired => "features.repaired",
    DroppedEmptyAfterClip => "dropped.empty_after_clip",
    DroppedInvalidAfterUnion => "dropped.invalid_after_union",
    MergeGroups => "merge.groups",
    MergeFeaturesIn => "merge.features_in",
    MergeFeaturesOut => "merge.features_out",
    MergePassThrough => "merge.pass_through",
    MergeFills => "merge.fills",
    UnionCalls => "union.calls",
    UnionVertices => "union.vertices_in",
    UnionFallbacks => "union.fallbacks",
    WindowShards => "window.shards",
    TilesOut => "tiles.out",
    TaskBytes => "tasks.bytes",
    TaskPieces => "tasks.pieces",
    TaskEstimate => "tasks.estimate",
    UnitsTimed => "units.timed",
    SeamsCompared => "seams.compared",
    SeamSteps => "seams.steps",
    SeamsExcused => "seams.excused",
    SeamExcusedSteps => "seams.excused_steps",
    WorldEdgeExcused => "seams.world_edge_excused",
    WorldEdgeExcusedSteps => "seams.world_edge_excused_steps",
    CellsRepaired => "cells.repaired",
    NsTask => "bake.ns.task",
    NsWindow => "bake.ns.window",
    NsFind => "bake.ns.find",
    NsPolygons => "bake.ns.polygons",
    NsUnion => "bake.ns.union",
    NsMerge => "bake.ns.merge",
    NsLines => "bake.ns.lines",
    NsPoints => "bake.ns.points",
    NsAttributes => "bake.ns.attributes",
    NsOrder => "bake.ns.order",
    NsShapes => "bake.ns.shapes",
    NsEncode => "bake.ns.encode",
    NsSeams => "bake.ns.seams",
}

// One u64 per `Counter`, added per block; `Run::add_counts` reports them by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts(pub [u64; Counter::ALL.len()]);

impl Default for Counts {
    fn default() -> Counts {
        Counts([0; Counter::ALL.len()])
    }
}

impl Index<Counter> for Counts {
    type Output = u64;

    #[inline]
    fn index(&self, c: Counter) -> &u64 {
        &self.0[c as usize]
    }
}

impl IndexMut<Counter> for Counts {
    #[inline]
    fn index_mut(&mut self, c: Counter) -> &mut u64 {
        &mut self.0[c as usize]
    }
}

impl AddAssign<&Counts> for Counts {
    fn add_assign(&mut self, other: &Counts) {
        for (a, b) in self.0.iter_mut().zip(other.0) {
            *a += b;
        }
    }
}
