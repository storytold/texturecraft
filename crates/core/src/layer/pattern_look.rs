use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use super::{FurFlow, HalftoneTone, ProceduralKind, RampDirection};

/// A pattern's own controls beyond the ones every pattern shares, for the kinds drawn to tile: their scale is a whole number of repeats, so they meet themselves seamlessly at the edges of every repeat
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PatternLook {
    /// Clouds, Soft clouds and Dark clouds
    Clouds {
        /// How far a broad wave pushes the clouds around, 0 (none) to 1
        #[serde(default)]
        disorder: f32,
    },
    /// Fine noise: round grains with brighter specks on a darker ground
    Noise {
        /// How far a broad wave pushes the grains around, 0 (none) to 1
        #[serde(default)]
        disorder: f32,
    },
    /// Hammered: shallow round dents packed edge to edge, meeting in low ridges
    Hammered {
        /// How deep the dents go, 0 (flat) to 1
        #[serde(default = "PatternLook::default_depth")]
        depth: f32,
        /// The dents' shape, 0 (cone-like facets) to 1 (round dishes)
        #[serde(default = "PatternLook::default_dent_roundness")]
        roundness: f32,
        /// How much the dents' depth differs, 0 (all alike) to 1
        #[serde(default = "PatternLook::default_dent_variation")]
        variation: f32,
    },
    /// Crumpled foil: no controls beyond the shared ones
    CrumpledFoil,
    /// Cells: bright round cells, darker where they meet; no controls beyond the shared ones
    Cells,
    /// Cell outlines: white cells with black outlines
    CellOutlines {
        /// How wide the outlines are, 0 (a hairline) to 4
        #[serde(default = "PatternLook::default_outline_width")]
        width: f32,
    },
    /// Faint cells: white cells with thin lines
    FaintCells {
        /// How dark the lines are, 0 (light grey) to 1 (black)
        #[serde(default = "PatternLook::default_line_darkness")]
        darkness: f32,
    },
    /// Cell patches: a flat random tone per cell; no controls beyond the shared ones
    CellPatches,
    /// Fabric weave: blocks of rounded threads
    Weave {
        /// Turns the weave 45° (and makes it √2 larger, so it still repeats whole)
        #[serde(default)]
        diagonal: bool,
    },
    /// Twill weave: columns of slanted stitches
    Twill {
        /// Turns the weave 45° (and makes it √2 larger, so it still repeats whole)
        #[serde(default = "PatternLook::default_twill_diagonal")]
        diagonal: bool,
        /// How far waves push the stitches around, 0 (none) to 1 (about three stitches)
        #[serde(default)]
        disorder: f32,
    },
    /// Strip weave: flat strips over and under each other
    StripWeave {
        /// Turns the weave 45° (and makes it √2 larger, so it still repeats whole)
        #[serde(default)]
        diagonal: bool,
    },
    /// Basket weave: wide strips that sink where they pass under
    BasketWeave {
        /// Turns the weave 45° (and makes it √2 larger, so it still repeats whole)
        #[serde(default)]
        diagonal: bool,
    },
    /// Brushed: rows of smooth streaks along the brushing, each row its own run of light and dark tones
    Brushed {
        /// How long the streaks run, from 1/512 of the repeat (fine grain) to 1 (across the whole repeat)
        #[serde(default = "PatternLook::default_streak_length")]
        length: f32,
        /// Rows of streaks per repeat
        #[serde(default = "PatternLook::default_rows")]
        rows: u32,
        /// Runs the streaks down instead of across
        #[serde(default)]
        vertical: bool,
    },
    /// Smooth noise: tiling gradient noise, with finer layers and a squash across
    SmoothNoise {
        /// Layers of noise, each twice as fine as the last, 1 (one smooth layer) to 8
        #[serde(default = "PatternLook::default_count")]
        detail: u32,
        /// How many times each layer is squashed down more than the one before, 1 (round blots) to 8 (fine layers in long streaks across)
        #[serde(default = "PatternLook::default_count")]
        stretch: u32,
    },
    /// Ridged noise: layers of tiling gradient noise folded into thin dark creases between brighter bulges
    RidgedNoise {
        /// Layers of creases, each twice as fine as the last, 1 to 8
        #[serde(default = "PatternLook::default_ridged_detail")]
        detail: u32,
        /// How thin the creases are, 0 (wide soft valleys) to 1 (sharp hairlines)
        #[serde(default = "PatternLook::default_sharpness")]
        sharpness: f32,
    },
    /// Domed cells: each cell a dome, brightest in its middle
    DomedCells {
        /// Layers of cells, each twice as fine as the last, 1 to 5
        #[serde(default = "PatternLook::default_count")]
        detail: u32,
        /// The domes' tips, 0 (pointed cones) to 1 (round domes)
        #[serde(default = "PatternLook::default_roundness")]
        roundness: f32,
        /// How much the cells' brightness differs, 0 (all alike) to 1
        #[serde(default = "PatternLook::default_variation")]
        variation: f32,
    },
    /// Skin pores: grainy, mottled skin crossed by networks of fine creases, with small round pores sitting along the creases
    SkinPores {
        /// The share of places along the creases holding a pore, 0 (none) to 1
        #[serde(default = "PatternLook::default_pores")]
        pores: f32,
        /// How large the pores are, 0.4 to 2 (1: about half the space between them across)
        #[serde(default = "PatternLook::default_size")]
        pore_size: f32,
        /// How deep the creases cut, 0 (none) to 1
        #[serde(default = "PatternLook::default_creases")]
        creases: f32,
    },
    /// Moss: domed clumps at three sizes lit from above, with torn edges, gathered into masses with dark gaps between
    Moss {
        /// How much of the surface the masses cover, 0 to 1
        #[serde(default = "PatternLook::default_coverage")]
        coverage: f32,
        /// How large the clumps are, 0.5 to 1
        #[serde(default = "PatternLook::default_size")]
        clump_size: f32,
        /// How strong the fine flecks and grain are, 0 (none) to 1
        #[serde(default = "PatternLook::default_moss_grain")]
        grain: f32,
    },
    /// Woodland camouflage: hard-edged blobs in dark, mid and light tones over a base, one large blob field per repeat
    Camouflage {
        /// How much of the base the blobs cover, 0 to 1
        #[serde(default = "PatternLook::default_coverage")]
        coverage: f32,
        /// How much the blob edges wander, 0 (smooth) to 1
        #[serde(default = "PatternLook::default_wobble")]
        wobble: f32,
    },
    /// Digital camo: square blocks in three flat tones, gathered into stepped blobs and bars
    DigitalCamo {
        /// Blocks across one repeat, 2 to 32
        #[serde(default = "PatternLook::default_camo_blocks")]
        blocks: u32,
        /// How many blocks across the shapes are, 2 to 12
        #[serde(default = "PatternLook::default_camo_shape")]
        shape: u32,
        /// The share of shapes in the dark tone, 0.1 to 0.6
        #[serde(default = "PatternLook::default_camo_dark")]
        dark: f32,
        /// The share of shapes in the light tone, 0.1 to 0.6
        #[serde(default = "PatternLook::default_camo_light")]
        light: f32,
        /// How many layers of shapes are painted over each other, 1 to 4
        #[serde(default = "PatternLook::default_camo_layers")]
        layers: u32,
    },
    /// Tiles: square tiles in rows and columns with grout between
    Tiles {
        /// How much of its cell a tile covers, 0 (none) to 1.2 (the tiles run together)
        #[serde(default = "PatternLook::default_tile_size")]
        size: f32,
        /// How soft the tiles' edges are, 0 (a sharp step) to 0.5
        #[serde(default = "PatternLook::default_softness")]
        softness: f32,
        /// How much the tiles' brightness differs, 0 (all alike) to 1
        #[serde(default)]
        variation: f32,
    },
    /// Bricks: rows of bricks twice as long as tall, in mortar
    Bricks {
        /// How wide the mortar joints are, 0 (none) to 0.2 of a brick's length
        #[serde(default = "PatternLook::default_mortar")]
        mortar: f32,
        /// How far each row is shifted, 0 (stacked) to 0.5 (half a brick)
        #[serde(default = "PatternLook::default_offset")]
        offset: f32,
        /// How wide the bricks' rounded edges are, 0 (a sharp step) to 0.25
        #[serde(default)]
        bevel: f32,
        /// How much the bricks' brightness differs, 0 (all alike) to 1
        #[serde(default)]
        variation: f32,
    },
    /// Random tiles: rectangles of many sizes whose joints meet in T shapes and never run on past two cells, some split into smaller ones
    RandomTiles {
        /// How many times a tile may be split, 0 to 4
        #[serde(default = "PatternLook::default_splits")]
        splits: u32,
        /// How wide the flat joints are, 0 (none) to 0.1 of a cell
        #[serde(default = "PatternLook::default_tile_gap")]
        gap: f32,
        /// How wide the tiles' rounded edges are, 0 (a sharp step) to 0.25
        #[serde(default = "PatternLook::default_tile_bevel")]
        bevel: f32,
        /// How much the tiles' brightness differs, 0 (all alike) to 1
        #[serde(default)]
        variation: f32,
    },
    /// Hexagons: outlines with gaps at the corners, over a fill bright in the middle
    Hexagons {
        /// How wide the outlines are, 0 (none) to 0.3 of a hexagon
        #[serde(default = "PatternLook::default_hexagon_outline")]
        outline: f32,
        /// How much of each outline's ends is cut away at the corners, 0 to 0.29
        #[serde(default = "PatternLook::default_hexagon_gap")]
        gap: f32,
        /// How bright the fill's middle is, 0 (none) to 1
        #[serde(default)]
        fill: f32,
        /// How much the fills' brightness differs, 0 (all alike) to 1
        #[serde(default)]
        variation: f32,
    },
    /// Strip flooring: long wooden boards in rows, their end joints staggered row to row
    StripFlooring {
        /// How many rows of boards a repeat holds, 4 to 24
        #[serde(default = "PatternLook::default_board_rows")]
        rows: u32,
        /// How many boards each row holds per repeat, 1 to 6
        #[serde(default = "PatternLook::default_boards")]
        boards: u32,
        /// How wide the joints are, 0 (none) to 0.3 of a board's width
        #[serde(default = "PatternLook::default_board_gap")]
        gap: f32,
        /// How much the boards' tone differs, 0 (all alike) to 1
        #[serde(default = "PatternLook::default_board_variation")]
        variation: f32,
    },
    /// Herringbone: wooden planks meeting at right angles in zig-zag rows
    Herringbone {
        /// How many zig-zags a repeat holds across and down, 1 to 6
        #[serde(default = "PatternLook::default_zigzags")]
        zigzags: u32,
        /// How long a plank is, 2 to 6 of its widths
        #[serde(default = "PatternLook::default_plank_length")]
        length: u32,
        /// How wide the joints are, 0 (none) to 0.3 of a plank's width
        #[serde(default = "PatternLook::default_board_gap")]
        gap: f32,
        /// How much the planks' tone differs, 0 (all alike) to 1
        #[serde(default = "PatternLook::default_plank_variation")]
        variation: f32,
    },
    /// Tread plate: raised rounded bars laid along each cell's diagonal, the diagonal turning cell to cell
    TreadPlate {
        /// How many bars lie side by side in a cell, 1 to 5
        #[serde(default = "PatternLook::default_bars")]
        bars: u32,
        /// How long a bar is, 0.15 to 0.48 of a cell
        #[serde(default = "PatternLook::default_bar_length")]
        length: f32,
        /// How wide a bar is, 0.03 to 0.15 of a cell
        #[serde(default = "PatternLook::default_bar_width")]
        width: f32,
        /// The plate's height between the bars, 0 to 0.5
        #[serde(default = "PatternLook::default_plate_base")]
        base: f32,
        /// How strong the plate's faint mottling is, 0 (none) to 0.3
        #[serde(default = "PatternLook::default_plate_grain")]
        grain: f32,
    },
    /// Checker: squares in two tones, two of each way per repeat
    Checker {
        /// How much the light squares' greys differ, 0 (all white) to 1
        #[serde(default)]
        variation: f32,
        /// The dark squares' tone, 0 (black) to 1
        #[serde(default)]
        dark: f32,
    },
    /// Stripes: a light and a dark stripe per repeat, slanted a whole number of repeats so they still tile
    Stripes {
        /// The light stripe's share of a repeat, 0 to 1
        #[serde(default = "PatternLook::default_stripe_width")]
        width: f32,
        /// How soft the stripes' edges are, 0 (a sharp step) to 0.5
        #[serde(default)]
        softness: f32,
        /// How many repeats across the stripes move per repeat down, -3 to 3 (0: upright)
        #[serde(default = "PatternLook::default_slant")]
        slant: i32,
    },
    /// Halftone dots: round dots on a square grid, each as large as its tone
    HalftoneDots {
        /// How many dots lie along a repeat, 4 to 64
        #[serde(default = "PatternLook::default_dots")]
        dots: u32,
        /// A dot's radius at full tone, 0.3 to 0.72 of the dot spacing (past 0.5 the dots merge)
        #[serde(default = "PatternLook::default_dot_size")]
        size: f32,
        /// What sets the dots' tone
        #[serde(default)]
        tone: HalftoneTone,
    },
    /// Wave scales: round scales in shifted rows, each row over the one above, drawn as concentric lines
    WaveScales {
        /// How many lines a scale holds, 1 to 8
        #[serde(default = "PatternLook::default_rings")]
        rings: u32,
        /// How wide a line is, 0.05 to 0.9 of the space between lines
        #[serde(default = "PatternLook::default_ring_line")]
        line: f32,
        /// How wide a scale's dark rim is, 0 (none) to 0.2 of its radius
        #[serde(default = "PatternLook::default_scale_outline")]
        outline: f32,
        /// How much a scale darkens toward its rim, 0 (flat) to 1
        #[serde(default = "PatternLook::default_scale_shade")]
        shade: f32,
    },
    /// Gradient: a ramp from black to white, once per repeat
    Gradient {
        /// The way the ramp brightens
        #[serde(default)]
        direction: RampDirection,
        /// Dark at both ends and light in the middle
        #[serde(default)]
        mirror: bool,
        /// How the ramp bends, 0.25 to 4 (1: straight; above 1 the bright end narrows)
        #[serde(default = "PatternLook::default_curve")]
        curve: f32,
    },
    /// Round gradient: a ramp around a centre or out from it, once per repeat
    RoundGradient {
        /// Brightening once around the centre, else outward from it
        #[serde(default = "PatternLook::default_around")]
        around: bool,
        /// Where the centre lies across a repeat, 0 to 1
        #[serde(default = "PatternLook::default_centre")]
        centre_x: f32,
        /// Where the centre lies down a repeat, 0 to 1
        #[serde(default = "PatternLook::default_centre")]
        centre_y: f32,
        /// Where the seam of the ramp around points, 0 to 360 degrees (0: right)
        #[serde(default)]
        angle: f32,
        /// How far the ramp outward reaches, 0.05 to 1 of a repeat (black past it)
        #[serde(default = "PatternLook::default_round_radius")]
        radius: f32,
    },
    /// Goose-eye twill: nested chevrons mirrored side to side and top to bottom, closing into diamonds, one motif per repeat
    GooseEye {
        /// How many light bands a half motif holds, 2 to 8
        #[serde(default = "PatternLook::default_bands")]
        bands: u32,
        /// How much of each band is light, 0.15 to 0.6
        #[serde(default = "PatternLook::default_band_width")]
        width: f32,
        /// How strongly woven threads shade the print, 0 (a flat print) to 1
        #[serde(default)]
        threads: f32,
    },
    /// Diamond brocade: a large X of two crossing bars split by thin lines, with diamonds at the corners and edges, one motif per repeat
    DiamondBrocade {
        /// How wide a bar is, 0.125 to 0.3125 of the motif
        #[serde(default = "PatternLook::default_arm_width")]
        width: f32,
        /// How far a bar reaches from the centre, 0.375 to 0.6875 of the motif
        #[serde(default = "PatternLook::default_arm_length")]
        length: f32,
        /// How wide the light lines splitting the bars are, 0.015 to 0.0625 of the motif
        #[serde(default = "PatternLook::default_split")]
        split: f32,
        /// How strongly woven threads shade the print, 0 (a flat print) to 1
        #[serde(default)]
        threads: f32,
    },
    /// Houndstooth: a dark and a light quarter joined by diagonal bands that make the teeth, one motif per repeat
    Houndstooth {
        /// How many bands a quarter holds, 1 (the classic check) to 3
        #[serde(default = "PatternLook::default_count")]
        teeth: u32,
        /// How strongly woven threads shade the print, 0 (a flat print) to 1
        #[serde(default)]
        threads: f32,
    },
    /// Chevron: dashes on a square grid stepping down one column after another, then back up, into V shapes, one V per repeat
    Chevron {
        /// How many columns each side of a V holds, 2 to 12
        #[serde(default = "PatternLook::default_chevron_columns")]
        columns: u32,
        /// How many cells a dash runs down, 1 to 4
        #[serde(default = "PatternLook::default_dash")]
        dash: u32,
        /// How strongly woven threads shade the print, 0 (a flat print) to 1
        #[serde(default)]
        threads: f32,
    },
    /// Knit stitches: columns of V-shaped stitches whose rounded yarn legs interlock, under a haze of fine wool fibres, one stitch column per scale step
    Knit {
        /// How strong the wool fibres are, 0 (smooth jersey) to 1 (fuzzy wool)
        #[serde(default = "PatternLook::default_fuzz")]
        fuzz: f32,
        /// How steeply the legs dive, in stitch rows across half a column, 0.5 to 2.5
        #[serde(default = "PatternLook::default_knit_slant")]
        slant: f32,
        /// How far the stitch columns sway, pinch and lean off straight, 0 (straight columns) to 1
        #[serde(default = "PatternLook::default_wander")]
        wander: f32,
    },
    /// Fur: short tapered strands laid along a flow
    Fur {
        /// How the strands run
        #[serde(default)]
        flow: FurFlow,
        /// How far the flow bends the strands, 0 (not at all) to 1
        #[serde(default = "PatternLook::default_waviness")]
        waviness: f32,
    },
}

impl PatternLook {
    /// The scales of the Clouds family (repeats per projection unit)
    const CLOUDS_SCALES: RangeInclusive<u32> = 1..=8;

    /// The scales of Fine noise: one turned grain cell per repeat (about 2.2 grains across it), so the scale is the count of cells across
    const NOISE_SCALES: RangeInclusive<u32> = 1..=16;
    const NOISE_SCALE: u32 = 7;

    /// The scales of Brushed: whole repeats of its rows and streaks
    const BRUSHED_SCALES: RangeInclusive<u32> = 1..=16;

    /// The range of Brushed's row count
    pub const BRUSHED_ROWS: RangeInclusive<u32> = 1..=512;

    /// The shortest streaks Brushed draws, as a share of the repeat
    pub const SHORTEST_STREAK: f32 = 1.0 / 512.0;

    /// The scales of Hammered: whole repeats of its dents
    const HAMMERED_SCALES: RangeInclusive<u32> = 1..=32;
    const HAMMERED_SCALE: u32 = 2;

    /// The scales of the Cells family: one cell per repeat, so the scale is the count across
    const CELLS_SCALES: RangeInclusive<u32> = 1..=256;
    const CELLS_SCALE: u32 = 32;

    /// The range of Cell outlines' width
    pub const OUTLINE_WIDTHS: RangeInclusive<f32> = 0.0..=4.0;

    /// The scales of the weaves: whole repeats
    const WEAVE_SCALES: RangeInclusive<u32> = 1..=16;

    /// The scales of Crumpled foil: whole repeats of its facets; its finest grain is 768 facets per repeat, so past 4 its finest facets would be about a texel or smaller even at 4096²
    const CRUMPLED_FOIL_SCALES: RangeInclusive<u32> = 1..=4;

    /// The scales of Smooth noise: one noise cell per repeat, so the scale is the count across
    const SMOOTH_NOISE_SCALES: RangeInclusive<u32> = 1..=64;
    const SMOOTH_NOISE_SCALE: u32 = 24;

    /// The default scale of Ridged noise: one noise cell per repeat, as Smooth noise
    const RIDGED_NOISE_SCALE: u32 = 24;

    /// The range of Smooth noise's Detail and Stretch
    pub const SMOOTH_NOISE_COUNTS: RangeInclusive<u32> = 1..=8;

    /// The range of Domed cells' Detail
    pub const DOMED_CELLS_DETAIL: RangeInclusive<u32> = 1..=5;
    const DOMED_CELLS_SCALE: u32 = 8;

    /// The range of Skin pores' Pore size
    pub const PORE_SIZES: RangeInclusive<f32> = 0.4..=2.0;

    /// The range of Moss's Clump size: past 1 a clump would reach beyond the cells searched for it
    pub const CLUMP_SIZES: RangeInclusive<f32> = 0.5..=1.0;

    /// The scales of Skin pores and Moss: whole repeats of their blobs
    const MOSS_SCALES: RangeInclusive<u32> = 1..=16;
    const SKIN_PORES_SCALE: u32 = 4;
    const MOSS_SCALE: u32 = 8;

    /// The scales of Camouflage: whole repeats of its noise
    const CAMOUFLAGE_SCALES: RangeInclusive<u32> = 1..=16;
    const CAMOUFLAGE_SCALE: u32 = 8;

    /// The ranges of Digital camo's controls, and its scales: whole repeats of its blocks
    pub const CAMO_BLOCKS: RangeInclusive<u32> = 2..=32;
    pub const CAMO_SHAPES: RangeInclusive<u32> = 2..=12;
    pub const CAMO_SHARES: RangeInclusive<f32> = 0.1..=0.6;
    pub const CAMO_LAYERS: RangeInclusive<u32> = 1..=4;
    const DIGITAL_CAMO_SCALES: RangeInclusive<u32> = 1..=16;
    const DIGITAL_CAMO_SCALE: u32 = 4;

    /// The ranges of the tile looks' controls
    pub const TILE_SIZES: RangeInclusive<f32> = 0.0..=1.2;
    pub const TILE_SOFTNESS: RangeInclusive<f32> = 0.0..=0.5;
    pub const MORTAR_WIDTHS: RangeInclusive<f32> = 0.0..=0.2;
    pub const ROW_OFFSETS: RangeInclusive<f32> = 0.0..=0.5;
    pub const TILE_BEVELS: RangeInclusive<f32> = 0.0..=0.25;
    pub const TILE_SPLITS: RangeInclusive<u32> = 0..=4;
    pub const TILE_GAPS: RangeInclusive<f32> = 0.0..=0.1;
    pub const HEXAGON_OUTLINES: RangeInclusive<f32> = 0.0..=0.3;
    pub const HEXAGON_GAPS: RangeInclusive<f32> = 0.0..=0.29;
    pub const TREAD_BARS: RangeInclusive<u32> = 1..=5;
    pub const BAR_LENGTHS: RangeInclusive<f32> = 0.15..=0.48;
    pub const BAR_WIDTHS: RangeInclusive<f32> = 0.03..=0.15;
    pub const PLATE_BASES: RangeInclusive<f32> = 0.0..=0.5;
    pub const PLATE_GRAINS: RangeInclusive<f32> = 0.0..=0.3;

    /// The ranges of the board looks' controls
    pub const BOARD_ROWS: RangeInclusive<u32> = 4..=24;
    pub const BOARDS: RangeInclusive<u32> = 1..=6;
    pub const BOARD_GAPS: RangeInclusive<f32> = 0.0..=0.3;
    pub const ZIGZAGS: RangeInclusive<u32> = 1..=6;
    pub const PLANK_LENGTHS: RangeInclusive<u32> = 2..=6;

    /// The scales of the board looks: whole repeats of their layout
    const BOARDS_SCALES: RangeInclusive<u32> = 1..=16;

    /// The ranges of the print looks' controls
    pub const BANDS: RangeInclusive<u32> = 2..=8;
    pub const BAND_WIDTHS: RangeInclusive<f32> = 0.15..=0.6;
    pub const ARM_WIDTHS: RangeInclusive<f32> = 0.125..=0.3125;
    pub const ARM_LENGTHS: RangeInclusive<f32> = 0.375..=0.6875;
    pub const SPLITS: RangeInclusive<f32> = 0.015..=0.0625;
    pub const TEETH: RangeInclusive<u32> = 1..=3;
    pub const CHEVRON_COLUMNS: RangeInclusive<u32> = 2..=12;
    pub const DASHES: RangeInclusive<u32> = 1..=4;

    /// The print looks' scale: motifs per repeat
    const PRINTS_SCALE: u32 = 3;

    /// The range of Knit's slant
    pub const KNIT_SLANTS: RangeInclusive<f32> = 0.5..=2.5;

    /// Knit's scales: stitch columns per repeat
    const KNIT_SCALES: RangeInclusive<u32> = 8..=128;
    const KNIT_SCALE: u32 = 64;

    /// The scales of the tile looks: whole repeats of their cells
    const TILES_SCALES: RangeInclusive<u32> = 1..=64;
    const TILES_SCALE: u32 = 10;
    const BRICKS_SCALE: u32 = 4;
    const RANDOM_TILES_SCALE: u32 = 5;
    const HEXAGONS_SCALE: u32 = 5;
    const TREAD_PLATE_SCALE: u32 = 4;

    /// The ranges of the line, dot and ramp looks' controls
    pub const STRIPE_SOFTNESS: RangeInclusive<f32> = 0.0..=0.5;
    pub const STRIPE_SLANTS: RangeInclusive<i32> = -3..=3;
    pub const HALFTONE_DOTS: RangeInclusive<u32> = 4..=64;
    pub const DOT_SIZES: RangeInclusive<f32> = 0.3..=0.72;
    pub const SCALE_RINGS: RangeInclusive<u32> = 1..=8;
    pub const RING_LINES: RangeInclusive<f32> = 0.05..=0.9;
    pub const SCALE_OUTLINES: RangeInclusive<f32> = 0.0..=0.2;
    pub const RAMP_CURVES: RangeInclusive<f32> = 0.25..=4.0;
    pub const ROUND_ANGLES: RangeInclusive<f32> = 0.0..=360.0;
    pub const ROUND_RADII: RangeInclusive<f32> = 0.05..=1.0;

    /// The default scales of the line, dot and ramp looks (they take the tile looks' range)
    const CHECKER_SCALE: u32 = 1;
    const STRIPES_SCALE: u32 = 10;
    const HALFTONE_SCALE: u32 = 1;
    const WAVE_SCALES_SCALE: u32 = 5;
    const GRADIENT_SCALE: u32 = 1;

    /// The scales of Fur: whole repeats of its strands
    const FUR_SCALES: RangeInclusive<u32> = 1..=16;
    const FUR_SCALE: u32 = 2;

    fn default_count() -> u32 {
        1
    }

    fn default_board_rows() -> u32 {
        12
    }

    fn default_boards() -> u32 {
        2
    }

    fn default_board_gap() -> f32 {
        0.03
    }

    fn default_board_variation() -> f32 {
        0.9
    }

    fn default_zigzags() -> u32 {
        2
    }

    fn default_plank_length() -> u32 {
        4
    }

    fn default_plank_variation() -> f32 {
        0.8
    }

    fn default_bands() -> u32 {
        4
    }

    fn default_band_width() -> f32 {
        0.28
    }

    fn default_arm_width() -> f32 {
        0.25
    }

    fn default_arm_length() -> f32 {
        0.61
    }

    fn default_split() -> f32 {
        0.028
    }

    fn default_chevron_columns() -> u32 {
        4
    }

    fn default_dash() -> u32 {
        2
    }

    fn default_fuzz() -> f32 {
        0.8
    }

    fn default_knit_slant() -> f32 {
        1.1
    }

    fn default_wander() -> f32 {
        0.5
    }

    fn default_roundness() -> f32 {
        0.37
    }

    fn default_variation() -> f32 {
        0.35
    }

    fn default_waviness() -> f32 {
        0.35
    }

    fn default_depth() -> f32 {
        0.5
    }

    fn default_dent_roundness() -> f32 {
        0.8
    }

    fn default_dent_variation() -> f32 {
        0.2
    }

    fn default_pores() -> f32 {
        0.85
    }

    fn default_size() -> f32 {
        1.0
    }

    fn default_creases() -> f32 {
        0.7
    }

    fn default_coverage() -> f32 {
        0.5
    }

    fn default_moss_grain() -> f32 {
        0.7
    }

    fn default_wobble() -> f32 {
        0.3
    }

    fn default_camo_blocks() -> u32 {
        8
    }

    fn default_camo_shape() -> u32 {
        4
    }

    fn default_camo_dark() -> f32 {
        0.34
    }

    fn default_camo_light() -> f32 {
        0.3
    }

    fn default_camo_layers() -> u32 {
        4
    }

    fn default_stripe_width() -> f32 {
        0.5
    }

    fn default_slant() -> i32 {
        -1
    }

    fn default_dots() -> u32 {
        24
    }

    fn default_dot_size() -> f32 {
        0.672
    }

    fn default_rings() -> u32 {
        4
    }

    fn default_ring_line() -> f32 {
        0.28
    }

    fn default_scale_outline() -> f32 {
        0.07
    }

    fn default_scale_shade() -> f32 {
        0.25
    }

    fn default_curve() -> f32 {
        1.0
    }

    fn default_around() -> bool {
        true
    }

    fn default_centre() -> f32 {
        0.5
    }

    fn default_round_radius() -> f32 {
        0.5
    }

    fn default_tile_size() -> f32 {
        0.765
    }

    fn default_softness() -> f32 {
        0.235
    }

    fn default_mortar() -> f32 {
        0.031
    }

    fn default_offset() -> f32 {
        0.5
    }

    fn default_splits() -> u32 {
        1
    }

    fn default_tile_gap() -> f32 {
        0.02
    }

    fn default_tile_bevel() -> f32 {
        0.06
    }

    fn default_hexagon_outline() -> f32 {
        0.095
    }

    fn default_hexagon_gap() -> f32 {
        0.056
    }

    fn default_bars() -> u32 {
        1
    }

    fn default_bar_length() -> f32 {
        0.46
    }

    fn default_bar_width() -> f32 {
        0.13
    }

    fn default_plate_base() -> f32 {
        0.12
    }

    fn default_plate_grain() -> f32 {
        0.05
    }

    fn default_ridged_detail() -> u32 {
        4
    }

    fn default_sharpness() -> f32 {
        0.5
    }

    fn default_streak_length() -> f32 {
        0.25
    }

    /// The width of a new Cell outlines look
    pub fn default_outline_width() -> f32 {
        2.0
    }

    /// The darkness of a new Faint cells look
    pub fn default_line_darkness() -> f32 {
        0.5
    }

    fn default_twill_diagonal() -> bool {
        true
    }

    fn default_rows() -> u32 {
        256
    }

    /// The look a pattern of `kind` starts with, or None when the kind has none
    pub fn default_for(kind: ProceduralKind) -> Option<PatternLook> {
        match kind {
            ProceduralKind::Clouds | ProceduralKind::SoftClouds | ProceduralKind::DarkClouds => Some(PatternLook::Clouds { disorder: 0.0 }),
            ProceduralKind::Noise => Some(PatternLook::Noise { disorder: 0.0 }),
            ProceduralKind::Hammered => Some(PatternLook::Hammered {
                depth: PatternLook::default_depth(),
                roundness: PatternLook::default_dent_roundness(),
                variation: PatternLook::default_dent_variation(),
            }),
            ProceduralKind::CrumpledFoil => Some(PatternLook::CrumpledFoil),
            ProceduralKind::Weave => Some(PatternLook::Weave { diagonal: false }),
            ProceduralKind::Twill => Some(PatternLook::Twill { diagonal: PatternLook::default_twill_diagonal(), disorder: 0.0 }),
            ProceduralKind::StripWeave => Some(PatternLook::StripWeave { diagonal: false }),
            ProceduralKind::BasketWeave => Some(PatternLook::BasketWeave { diagonal: false }),
            ProceduralKind::Cells => Some(PatternLook::Cells),
            ProceduralKind::CellOutlines => Some(PatternLook::CellOutlines { width: PatternLook::default_outline_width() }),
            ProceduralKind::FaintCells => Some(PatternLook::FaintCells { darkness: PatternLook::default_line_darkness() }),
            ProceduralKind::CellPatches => Some(PatternLook::CellPatches),
            ProceduralKind::Brushed => {
                Some(PatternLook::Brushed { length: PatternLook::default_streak_length(), rows: PatternLook::default_rows(), vertical: false })
            }
            ProceduralKind::Perlin => Some(PatternLook::SmoothNoise { detail: PatternLook::default_count(), stretch: PatternLook::default_count() }),
            ProceduralKind::RidgedNoise => {
                Some(PatternLook::RidgedNoise { detail: PatternLook::default_ridged_detail(), sharpness: PatternLook::default_sharpness() })
            }
            ProceduralKind::Voronoi => Some(PatternLook::DomedCells {
                detail: PatternLook::default_count(),
                roundness: PatternLook::default_roundness(),
                variation: PatternLook::default_variation(),
            }),
            ProceduralKind::Pores => Some(PatternLook::SkinPores {
                pores: PatternLook::default_pores(),
                pore_size: PatternLook::default_size(),
                creases: PatternLook::default_creases(),
            }),
            ProceduralKind::Moss => Some(PatternLook::Moss {
                coverage: PatternLook::default_coverage(),
                clump_size: PatternLook::default_size(),
                grain: PatternLook::default_moss_grain(),
            }),
            ProceduralKind::Camouflage => Some(PatternLook::Camouflage { coverage: PatternLook::default_coverage(), wobble: PatternLook::default_wobble() }),
            ProceduralKind::DigitalCamo => Some(PatternLook::DigitalCamo {
                blocks: PatternLook::default_camo_blocks(),
                shape: PatternLook::default_camo_shape(),
                dark: PatternLook::default_camo_dark(),
                light: PatternLook::default_camo_light(),
                layers: PatternLook::default_camo_layers(),
            }),
            ProceduralKind::Tiles => {
                Some(PatternLook::Tiles { size: PatternLook::default_tile_size(), softness: PatternLook::default_softness(), variation: 0.0 })
            }
            ProceduralKind::Bricks => {
                Some(PatternLook::Bricks { mortar: PatternLook::default_mortar(), offset: PatternLook::default_offset(), bevel: 0.0, variation: 0.0 })
            }
            ProceduralKind::RandomTiles => Some(PatternLook::RandomTiles {
                splits: PatternLook::default_splits(),
                gap: PatternLook::default_tile_gap(),
                bevel: PatternLook::default_tile_bevel(),
                variation: 0.0,
            }),
            ProceduralKind::HexagonTiles => Some(PatternLook::Hexagons {
                outline: PatternLook::default_hexagon_outline(),
                gap: PatternLook::default_hexagon_gap(),
                fill: 0.0,
                variation: 0.0,
            }),
            ProceduralKind::TreadPlate => Some(PatternLook::TreadPlate {
                bars: PatternLook::default_bars(),
                length: PatternLook::default_bar_length(),
                width: PatternLook::default_bar_width(),
                base: PatternLook::default_plate_base(),
                grain: PatternLook::default_plate_grain(),
            }),
            ProceduralKind::StripFlooring => Some(PatternLook::StripFlooring {
                rows: PatternLook::default_board_rows(),
                boards: PatternLook::default_boards(),
                gap: PatternLook::default_board_gap(),
                variation: PatternLook::default_board_variation(),
            }),
            ProceduralKind::HerringbonePlanks => Some(PatternLook::Herringbone {
                zigzags: PatternLook::default_zigzags(),
                length: PatternLook::default_plank_length(),
                gap: PatternLook::default_board_gap(),
                variation: PatternLook::default_plank_variation(),
            }),
            ProceduralKind::GooseEye => {
                Some(PatternLook::GooseEye { bands: PatternLook::default_bands(), width: PatternLook::default_band_width(), threads: 0.0 })
            }
            ProceduralKind::DiamondBrocade => Some(PatternLook::DiamondBrocade {
                width: PatternLook::default_arm_width(),
                length: PatternLook::default_arm_length(),
                split: PatternLook::default_split(),
                threads: 0.0,
            }),
            ProceduralKind::Houndstooth => Some(PatternLook::Houndstooth { teeth: PatternLook::default_count(), threads: 0.0 }),
            ProceduralKind::Knit => {
                Some(PatternLook::Knit { fuzz: PatternLook::default_fuzz(), slant: PatternLook::default_knit_slant(), wander: PatternLook::default_wander() })
            }
            ProceduralKind::Chevron => {
                Some(PatternLook::Chevron { columns: PatternLook::default_chevron_columns(), dash: PatternLook::default_dash(), threads: 0.0 })
            }
            ProceduralKind::Checker => Some(PatternLook::Checker { variation: 0.0, dark: 0.0 }),
            ProceduralKind::Stripes => {
                Some(PatternLook::Stripes { width: PatternLook::default_stripe_width(), softness: 0.0, slant: PatternLook::default_slant() })
            }
            ProceduralKind::HalftoneDots => {
                Some(PatternLook::HalftoneDots { dots: PatternLook::default_dots(), size: PatternLook::default_dot_size(), tone: HalftoneTone::default() })
            }
            ProceduralKind::WaveScales => Some(PatternLook::WaveScales {
                rings: PatternLook::default_rings(),
                line: PatternLook::default_ring_line(),
                outline: PatternLook::default_scale_outline(),
                shade: PatternLook::default_scale_shade(),
            }),
            ProceduralKind::Gradient => Some(PatternLook::Gradient { direction: RampDirection::default(), mirror: false, curve: PatternLook::default_curve() }),
            ProceduralKind::RoundGradient => Some(PatternLook::RoundGradient {
                around: PatternLook::default_around(),
                centre_x: PatternLook::default_centre(),
                centre_y: PatternLook::default_centre(),
                angle: 0.0,
                radius: PatternLook::default_round_radius(),
            }),
            ProceduralKind::SmoothFur => Some(PatternLook::Fur { flow: FurFlow::default(), waviness: PatternLook::default_waviness() }),
            _ => None,
        }
    }

    /// Whether `kind` only exists with a look: kinds added with their look have no earlier drawing to keep
    pub fn required_by(kind: ProceduralKind) -> bool {
        matches!(
            kind,
            ProceduralKind::SoftClouds
                | ProceduralKind::DarkClouds
                | ProceduralKind::CrumpledFoil
                | ProceduralKind::CellOutlines
                | ProceduralKind::FaintCells
                | ProceduralKind::CellPatches
                | ProceduralKind::StripWeave
                | ProceduralKind::RidgedNoise
                | ProceduralKind::Moss
                | ProceduralKind::DigitalCamo
                | ProceduralKind::RandomTiles
                | ProceduralKind::TreadPlate
                | ProceduralKind::RoundGradient
                | ProceduralKind::Houndstooth
                | ProceduralKind::Chevron
        )
    }

    /// The whole-number scales a pattern of `kind` takes with its look, None when the kind has no look
    pub fn scales(kind: ProceduralKind) -> Option<RangeInclusive<u32>> {
        PatternLook::default_for(kind).map(|look| match look {
            PatternLook::Clouds { .. } => PatternLook::CLOUDS_SCALES,
            PatternLook::Noise { .. } => PatternLook::NOISE_SCALES,
            PatternLook::Hammered { .. } => PatternLook::HAMMERED_SCALES,
            PatternLook::Brushed { .. } => PatternLook::BRUSHED_SCALES,
            PatternLook::CrumpledFoil => PatternLook::CRUMPLED_FOIL_SCALES,
            PatternLook::Weave { .. } | PatternLook::Twill { .. } | PatternLook::StripWeave { .. } | PatternLook::BasketWeave { .. } => {
                PatternLook::WEAVE_SCALES
            }
            PatternLook::Cells
            | PatternLook::CellOutlines { .. }
            | PatternLook::FaintCells { .. }
            | PatternLook::CellPatches
            | PatternLook::DomedCells { .. } => PatternLook::CELLS_SCALES,
            PatternLook::SmoothNoise { .. } | PatternLook::RidgedNoise { .. } => PatternLook::SMOOTH_NOISE_SCALES,
            PatternLook::Fur { .. } => PatternLook::FUR_SCALES,
            PatternLook::SkinPores { .. } | PatternLook::Moss { .. } => PatternLook::MOSS_SCALES,
            PatternLook::Camouflage { .. } => PatternLook::CAMOUFLAGE_SCALES,
            PatternLook::DigitalCamo { .. } => PatternLook::DIGITAL_CAMO_SCALES,
            PatternLook::Tiles { .. }
            | PatternLook::Bricks { .. }
            | PatternLook::RandomTiles { .. }
            | PatternLook::Hexagons { .. }
            | PatternLook::TreadPlate { .. }
            | PatternLook::Checker { .. }
            | PatternLook::Stripes { .. }
            | PatternLook::HalftoneDots { .. }
            | PatternLook::WaveScales { .. }
            | PatternLook::Gradient { .. }
            | PatternLook::RoundGradient { .. }
            | PatternLook::GooseEye { .. }
            | PatternLook::DiamondBrocade { .. }
            | PatternLook::Houndstooth { .. }
            | PatternLook::Chevron { .. } => PatternLook::TILES_SCALES,
            PatternLook::Knit { .. } => PatternLook::KNIT_SCALES,
            PatternLook::StripFlooring { .. } | PatternLook::Herringbone { .. } => PatternLook::BOARDS_SCALES,
        })
    }

    /// The scale a pattern of `kind` starts at with its look
    pub fn default_scale(kind: ProceduralKind) -> Option<u32> {
        PatternLook::default_for(kind).map(|look| match look {
            PatternLook::Clouds { .. } => *PatternLook::CLOUDS_SCALES.start(),
            PatternLook::Noise { .. } => PatternLook::NOISE_SCALE,
            PatternLook::Hammered { .. } => PatternLook::HAMMERED_SCALE,
            PatternLook::Brushed { .. } => *PatternLook::BRUSHED_SCALES.start(),
            PatternLook::CrumpledFoil => *PatternLook::CRUMPLED_FOIL_SCALES.start(),
            PatternLook::Weave { .. } | PatternLook::Twill { .. } | PatternLook::StripWeave { .. } | PatternLook::BasketWeave { .. } => {
                *PatternLook::WEAVE_SCALES.start()
            }
            PatternLook::Cells | PatternLook::CellOutlines { .. } | PatternLook::FaintCells { .. } | PatternLook::CellPatches => PatternLook::CELLS_SCALE,
            PatternLook::SmoothNoise { .. } => PatternLook::SMOOTH_NOISE_SCALE,
            PatternLook::RidgedNoise { .. } => PatternLook::RIDGED_NOISE_SCALE,
            PatternLook::DomedCells { .. } => PatternLook::DOMED_CELLS_SCALE,
            PatternLook::Fur { .. } => PatternLook::FUR_SCALE,
            PatternLook::SkinPores { .. } => PatternLook::SKIN_PORES_SCALE,
            PatternLook::Moss { .. } => PatternLook::MOSS_SCALE,
            PatternLook::Camouflage { .. } => PatternLook::CAMOUFLAGE_SCALE,
            PatternLook::DigitalCamo { .. } => PatternLook::DIGITAL_CAMO_SCALE,
            PatternLook::Tiles { .. } => PatternLook::TILES_SCALE,
            PatternLook::Bricks { .. } => PatternLook::BRICKS_SCALE,
            PatternLook::RandomTiles { .. } => PatternLook::RANDOM_TILES_SCALE,
            PatternLook::Hexagons { .. } => PatternLook::HEXAGONS_SCALE,
            PatternLook::TreadPlate { .. } => PatternLook::TREAD_PLATE_SCALE,
            PatternLook::StripFlooring { .. } | PatternLook::Herringbone { .. } => *PatternLook::BOARDS_SCALES.start(),
            PatternLook::GooseEye { .. } | PatternLook::DiamondBrocade { .. } | PatternLook::Houndstooth { .. } | PatternLook::Chevron { .. } => {
                PatternLook::PRINTS_SCALE
            }
            PatternLook::Knit { .. } => PatternLook::KNIT_SCALE,
            PatternLook::Checker { .. } => PatternLook::CHECKER_SCALE,
            PatternLook::Stripes { .. } => PatternLook::STRIPES_SCALE,
            PatternLook::HalftoneDots { .. } => PatternLook::HALFTONE_SCALE,
            PatternLook::WaveScales { .. } => PatternLook::WAVE_SCALES_SCALE,
            PatternLook::Gradient { .. } | PatternLook::RoundGradient { .. } => PatternLook::GRADIENT_SCALE,
        })
    }

    /// Whether this look holds the controls of `kind`
    pub fn fits(&self, kind: ProceduralKind) -> bool {
        PatternLook::default_for(kind).is_some_and(|default| std::mem::discriminant(&default) == std::mem::discriminant(self))
    }

    /// This look with every control in range (a saved project is hostile input)
    pub fn clamped(&self) -> PatternLook {
        let unit = |value: f32| if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 };
        let within = |value: f32, range: RangeInclusive<f32>| if value.is_finite() { value.clamp(*range.start(), *range.end()) } else { *range.end() };
        match *self {
            PatternLook::Clouds { disorder } => PatternLook::Clouds { disorder: unit(disorder) },
            PatternLook::Noise { disorder } => PatternLook::Noise { disorder: unit(disorder) },
            PatternLook::Hammered { depth, roundness, variation } => {
                PatternLook::Hammered { depth: unit(depth), roundness: unit(roundness), variation: unit(variation) }
            }
            PatternLook::CrumpledFoil => PatternLook::CrumpledFoil,
            PatternLook::Weave { diagonal } => PatternLook::Weave { diagonal },
            PatternLook::Twill { diagonal, disorder } => PatternLook::Twill { diagonal, disorder: unit(disorder) },
            PatternLook::StripWeave { diagonal } => PatternLook::StripWeave { diagonal },
            PatternLook::BasketWeave { diagonal } => PatternLook::BasketWeave { diagonal },
            PatternLook::Cells => PatternLook::Cells,
            PatternLook::CellOutlines { width } => PatternLook::CellOutlines {
                width: if width.is_finite() { width.clamp(*PatternLook::OUTLINE_WIDTHS.start(), *PatternLook::OUTLINE_WIDTHS.end()) } else { 0.0 },
            },
            PatternLook::FaintCells { darkness } => PatternLook::FaintCells { darkness: unit(darkness) },
            PatternLook::CellPatches => PatternLook::CellPatches,
            PatternLook::Brushed { length, rows, vertical } => PatternLook::Brushed {
                length: if length.is_finite() { length.clamp(PatternLook::SHORTEST_STREAK, 1.0) } else { 1.0 },
                rows: rows.clamp(*PatternLook::BRUSHED_ROWS.start(), *PatternLook::BRUSHED_ROWS.end()),
                vertical,
            },
            PatternLook::SmoothNoise { detail, stretch } => {
                let counts = PatternLook::SMOOTH_NOISE_COUNTS;
                PatternLook::SmoothNoise { detail: detail.clamp(*counts.start(), *counts.end()), stretch: stretch.clamp(*counts.start(), *counts.end()) }
            }
            PatternLook::RidgedNoise { detail, sharpness } => {
                let counts = PatternLook::SMOOTH_NOISE_COUNTS;
                PatternLook::RidgedNoise { detail: detail.clamp(*counts.start(), *counts.end()), sharpness: unit(sharpness) }
            }
            PatternLook::DomedCells { detail, roundness, variation } => PatternLook::DomedCells {
                detail: detail.clamp(*PatternLook::DOMED_CELLS_DETAIL.start(), *PatternLook::DOMED_CELLS_DETAIL.end()),
                roundness: unit(roundness),
                variation: unit(variation),
            },
            PatternLook::Fur { flow, waviness } => PatternLook::Fur { flow, waviness: unit(waviness) },
            PatternLook::SkinPores { pores, pore_size, creases } => {
                PatternLook::SkinPores { pores: unit(pores), pore_size: within(pore_size, PatternLook::PORE_SIZES), creases: unit(creases) }
            }
            PatternLook::Moss { coverage, clump_size, grain } => {
                PatternLook::Moss { coverage: unit(coverage), clump_size: within(clump_size, PatternLook::CLUMP_SIZES), grain: unit(grain) }
            }
            PatternLook::Camouflage { coverage, wobble } => PatternLook::Camouflage { coverage: unit(coverage), wobble: unit(wobble) },
            PatternLook::DigitalCamo { blocks, shape, dark, light, layers } => PatternLook::DigitalCamo {
                blocks: blocks.clamp(*PatternLook::CAMO_BLOCKS.start(), *PatternLook::CAMO_BLOCKS.end()),
                shape: shape.clamp(*PatternLook::CAMO_SHAPES.start(), *PatternLook::CAMO_SHAPES.end()),
                dark: within(dark, PatternLook::CAMO_SHARES),
                light: within(light, PatternLook::CAMO_SHARES),
                layers: layers.clamp(*PatternLook::CAMO_LAYERS.start(), *PatternLook::CAMO_LAYERS.end()),
            },
            PatternLook::Tiles { size, softness, variation } => PatternLook::Tiles {
                size: within(size, PatternLook::TILE_SIZES),
                softness: within(softness, PatternLook::TILE_SOFTNESS),
                variation: unit(variation),
            },
            PatternLook::Bricks { mortar, offset, bevel, variation } => PatternLook::Bricks {
                mortar: within(mortar, PatternLook::MORTAR_WIDTHS),
                offset: within(offset, PatternLook::ROW_OFFSETS),
                bevel: within(bevel, PatternLook::TILE_BEVELS),
                variation: unit(variation),
            },
            PatternLook::RandomTiles { splits, gap, bevel, variation } => PatternLook::RandomTiles {
                splits: splits.clamp(*PatternLook::TILE_SPLITS.start(), *PatternLook::TILE_SPLITS.end()),
                gap: within(gap, PatternLook::TILE_GAPS),
                bevel: within(bevel, PatternLook::TILE_BEVELS),
                variation: unit(variation),
            },
            PatternLook::Hexagons { outline, gap, fill, variation } => PatternLook::Hexagons {
                outline: within(outline, PatternLook::HEXAGON_OUTLINES),
                gap: within(gap, PatternLook::HEXAGON_GAPS),
                fill: unit(fill),
                variation: unit(variation),
            },
            PatternLook::TreadPlate { bars, length, width, base, grain } => PatternLook::TreadPlate {
                bars: bars.clamp(*PatternLook::TREAD_BARS.start(), *PatternLook::TREAD_BARS.end()),
                length: within(length, PatternLook::BAR_LENGTHS),
                width: within(width, PatternLook::BAR_WIDTHS),
                base: within(base, PatternLook::PLATE_BASES),
                grain: within(grain, PatternLook::PLATE_GRAINS),
            },
            PatternLook::StripFlooring { rows, boards, gap, variation } => PatternLook::StripFlooring {
                rows: rows.clamp(*PatternLook::BOARD_ROWS.start(), *PatternLook::BOARD_ROWS.end()),
                boards: boards.clamp(*PatternLook::BOARDS.start(), *PatternLook::BOARDS.end()),
                gap: within(gap, PatternLook::BOARD_GAPS),
                variation: unit(variation),
            },
            PatternLook::Herringbone { zigzags, length, gap, variation } => PatternLook::Herringbone {
                zigzags: zigzags.clamp(*PatternLook::ZIGZAGS.start(), *PatternLook::ZIGZAGS.end()),
                length: length.clamp(*PatternLook::PLANK_LENGTHS.start(), *PatternLook::PLANK_LENGTHS.end()),
                gap: within(gap, PatternLook::BOARD_GAPS),
                variation: unit(variation),
            },
            PatternLook::GooseEye { bands, width, threads } => PatternLook::GooseEye {
                bands: bands.clamp(*PatternLook::BANDS.start(), *PatternLook::BANDS.end()),
                width: within(width, PatternLook::BAND_WIDTHS),
                threads: unit(threads),
            },
            PatternLook::DiamondBrocade { width, length, split, threads } => PatternLook::DiamondBrocade {
                width: within(width, PatternLook::ARM_WIDTHS),
                length: within(length, PatternLook::ARM_LENGTHS),
                split: within(split, PatternLook::SPLITS),
                threads: unit(threads),
            },
            PatternLook::Houndstooth { teeth, threads } => {
                PatternLook::Houndstooth { teeth: teeth.clamp(*PatternLook::TEETH.start(), *PatternLook::TEETH.end()), threads: unit(threads) }
            }
            PatternLook::Chevron { columns, dash, threads } => PatternLook::Chevron {
                columns: columns.clamp(*PatternLook::CHEVRON_COLUMNS.start(), *PatternLook::CHEVRON_COLUMNS.end()),
                dash: dash.clamp(*PatternLook::DASHES.start(), *PatternLook::DASHES.end()),
                threads: unit(threads),
            },
            PatternLook::Knit { fuzz, slant, wander } => {
                PatternLook::Knit { fuzz: unit(fuzz), slant: within(slant, PatternLook::KNIT_SLANTS), wander: unit(wander) }
            }
            PatternLook::Checker { variation, dark } => PatternLook::Checker { variation: unit(variation), dark: unit(dark) },
            PatternLook::Stripes { width, softness, slant } => PatternLook::Stripes {
                width: unit(width),
                softness: within(softness, PatternLook::STRIPE_SOFTNESS),
                slant: slant.clamp(*PatternLook::STRIPE_SLANTS.start(), *PatternLook::STRIPE_SLANTS.end()),
            },
            PatternLook::HalftoneDots { dots, size, tone } => PatternLook::HalftoneDots {
                dots: dots.clamp(*PatternLook::HALFTONE_DOTS.start(), *PatternLook::HALFTONE_DOTS.end()),
                size: within(size, PatternLook::DOT_SIZES),
                tone,
            },
            PatternLook::WaveScales { rings, line, outline, shade } => PatternLook::WaveScales {
                rings: rings.clamp(*PatternLook::SCALE_RINGS.start(), *PatternLook::SCALE_RINGS.end()),
                line: within(line, PatternLook::RING_LINES),
                outline: within(outline, PatternLook::SCALE_OUTLINES),
                shade: unit(shade),
            },
            PatternLook::Gradient { direction, mirror, curve } => PatternLook::Gradient { direction, mirror, curve: within(curve, PatternLook::RAMP_CURVES) },
            PatternLook::RoundGradient { around, centre_x, centre_y, angle, radius } => PatternLook::RoundGradient {
                around,
                centre_x: unit(centre_x),
                centre_y: unit(centre_y),
                angle: within(angle, PatternLook::ROUND_ANGLES),
                radius: within(radius, PatternLook::ROUND_RADII),
            },
        }
    }
}
