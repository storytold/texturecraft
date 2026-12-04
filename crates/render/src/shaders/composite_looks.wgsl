// Patterns drawn with a look: one opcode per look family (gpu_composite_looks.rs), each reading its record in the side table

// The cloud stack's opcode and its family words (CLOUDS_OPCODE in gpu_composite_looks.rs, LookLowering::of in gpu_composite_looks/look_lowering.rs)
const LOOK_CLOUDS: u32 = 81u;
const CLOUDS_BASE_FREQUENCY: u32 = 1u;
const CLOUDS_LAYERS: u32 = 2u;
const CLOUDS_PERSISTENCE: u32 = 3u;
const CLOUDS_GAMMA: u32 = 4u;
const CLOUDS_RAISED_MEAN: u32 = 5u;
const CLOUDS_RAISED_SPREAD: u32 = 6u;
const CLOUDS_MEAN: u32 = 7u;
const CLOUDS_SPREAD: u32 = 8u;
const CLOUDS_REACH: u32 = 9u;
const CLOUDS_LAYERS_PER_DOUBLING: u32 = 10u;

// Each cloud layer's lattice turn and shift (CloudOctaves::TURNS and OFFSETS)
const CLOUDS_TURNS = array<vec2<i32>, 4>(vec2(2, 1), vec2(1, -2), vec2(2, -1), vec2(1, 2));
const CLOUDS_OFFSETS = array<vec2<f32>, 4>(vec2(0.375, 0.6875), vec2(0.75, 0.375), vec2(0.125, 0.0625), vec2(0.5, 0.75));

// The seed step between a stack's layers (cloud_octaves.rs LAYER_SEED_STRIDE)
const CLOUDS_LAYER_SEED_STRIDE: u32 = 31u;

// The cells' opcode and family words (CELLS_OPCODE in gpu_composite_looks.rs, LookLowering::of in gpu_composite_looks/look_lowering.rs)
const LOOK_CELLS: u32 = 82u;
const CELLS_STYLE: u32 = 1u;
const CELLS_CONTROL: u32 = 2u;
const CELLS_ROUND: u32 = 0u;
const CELLS_OUTLINES: u32 = 1u;
const CELLS_FAINT: u32 = 2u;

// The cells' drawing values (the constants of cells_look.rs, scattered_cell.rs and cell_edge.rs)
const CELLS_FALLOFF: f32 = 0.42;
const SCATTER_JITTER: f32 = 2.2;
const SCATTER_REACH: i32 = 2;
// The points searched, (2 * SCATTER_REACH + 1)² (scattered_cell's SPAN * SPAN)
const SCATTER_POINTS: i32 = 25;
const OUTLINE_HALF_WIDTH: f32 = 0.0142;
const OUTLINE_HALF_WIDTH_PER_STEP: f32 = 0.061;
const OUTLINE_SOFTNESS: f32 = 0.008;
const FAINT_LIGHTEST: f32 = 0.06;
const FAINT_SPREAD: f32 = 0.42;
const FAINT_CURVE: f32 = 1.5;
const FAINT_HALF_WIDTH: f32 = 0.007;
const FAINT_SOFTNESS: f32 = 0.005;
const EDGE_SALT: i32 = 3;
const EDGE_PAIR_STRIDE: i32 = 0x01F3;

// Crumpled foil's opcode and drawing values (CRUMPLED_FOIL_OPCODE; the constants of crumpled_foil.rs)
const LOOK_CRUMPLED_FOIL: u32 = 83u;
// The facet sizes and the tone knots (crumpled_foil's LAYERS, RAW_KNOTS and TONE_KNOTS)
const FOIL_LAYER_COUNT: u32 = 7u;
const FOIL_KNOT_COUNT: u32 = 17u;
const FOIL_LAYER_CELLS = array<u32, FOIL_LAYER_COUNT>(12u, 24u, 48u, 96u, 192u, 384u, 768u);
const FOIL_LAYER_WEIGHTS = array<f32, FOIL_LAYER_COUNT>(0.15, 0.6, 1.0, 1.0, 0.9, 1.0, 2.2);
const FOIL_LAYER_TILTS = array<f32, FOIL_LAYER_COUNT>(0.5, 0.7, 0.8, 0.8, 0.5, 0.4, 0.3);
const FOIL_LAYER_CREASES = array<f32, FOIL_LAYER_COUNT>(0.0, 0.3, 0.3, 0.0, 0.0, 0.0, 0.0);
const FOIL_LAYER_SALTS = array<u32, FOIL_LAYER_COUNT>(0x68E31DA4u, 0xB5297A4Du, 0x1B56C4E9u, 0x7FEB352Du, 0x846CA68Bu, 0xE6546B64u, 0x2C1B3C6Du);
const FOIL_GRAIN_FROM: u32 = 4u;
const FOIL_GRAIN_CELLS: u32 = 10u;
const FOIL_GRAIN_FLOOR: f32 = 0.25;
const FOIL_GRAIN_RANGE = vec2(0.35, 0.65);
const FOIL_GRAIN_SALT: u32 = 0x5BE0CD19u;
const FOIL_CREASE_WIDTH: f32 = 0.06;
const FOIL_WARP_CELLS: u32 = 6u;
const FOIL_WARP: f32 = 0.02;
const FOIL_FINE_WARP_CELLS: u32 = 40u;
const FOIL_FINE_WARP: f32 = 0.004;
const FOIL_WARP_SALTS = array<u32, 4>(0x3C6EF372u, 0xA54FF53Au, 0x510E527Fu, 0x9B05688Cu);
const FOIL_TILT_ACROSS: f32 = 97.0;
const FOIL_TILT_DOWN: f32 = 61.0;
const FOIL_RAW_KNOTS = array<f32, FOIL_KNOT_COUNT>(-0.08478, 0.22121, 0.27575, 0.30413, 0.34657, 0.39661, 0.4321, 0.46214, 0.49022, 0.51813, 0.54812, 0.5834, 0.63309, 0.67526, 0.70326, 0.75746, 1.03737);
const FOIL_TONE_KNOTS = array<f32, FOIL_KNOT_COUNT>(0.0, 0.0941, 0.1765, 0.2275, 0.3059, 0.4118, 0.4902, 0.5608, 0.6275, 0.698, 0.7725, 0.8431, 0.898, 0.9255, 0.9412, 0.9725, 1.0);

// The weaves' opcode and family words (WEAVE_OPCODE in gpu_composite_looks.rs, LookLowering::of in gpu_composite_looks/look_lowering.rs)
const LOOK_WEAVE: u32 = 84u;
const WEAVE_STYLE: u32 = 1u;
const WEAVE_DIAGONAL: u32 = 2u;
const WEAVE_DISORDER: u32 = 3u;
const WEAVE_FABRIC: u32 = 0u;
const WEAVE_TWILL: u32 = 1u;
const WEAVE_STRIPS: u32 = 2u;

// The weaves' drawing values (the constants of weave.rs)
const FABRIC_BLOCKS: f32 = 2.0;
const FABRIC_THREADS: f32 = 5.0;
const FABRIC_THREAD_HALF_WIDTH: f32 = 0.42;
const FABRIC_THREAD_END: f32 = 0.11;
const STRIP_CELLS: f32 = 2.0;
const STRIP_WIDTH: f32 = 0.389;
const BASKET_STRIP_WIDTH: f32 = 0.749;
const STRIP_SHADOW_LENGTH: f32 = 0.0625;
const STRIP_SHADOW_DEPTH: f32 = 0.24;
const TWILL_CELLS: f32 = 16.0;
const TWILL_COLUMN_OFFSET: f32 = 0.6135;
const TWILL_STITCH_START: f32 = 1.1163;
const TWILL_STITCH_LENGTH: f32 = 2.3844;
const TWILL_SPINE_TILT: f32 = 0.0641;
const TWILL_SPINE_BEND: f32 = -0.6906;
const TWILL_TUBE_WIDTH = vec2(0.145, 0.0837);
const TWILL_TUBE_TONE = vec2(1.2572, 0.5812);
const TWILL_TUBE_RISE: f32 = 0.9834;
const TWILL_TUBE_FALL: f32 = 0.6121;
const TWILL_BODY_TONE = vec2(0.9918, 0.3891);
const TWILL_BODY_EDGES = vec2(-0.3398, -0.2331);
const TWILL_BODY_EDGE_SOFTNESS: f32 = 0.3;
const TWILL_BODY_LEAN: f32 = -0.3;
const TWILL_BODY_START: f32 = 0.4699;
const TWILL_BODY_RISE: f32 = 0.7659;
const TWILL_BODY_END: f32 = 2.1075;
const TWILL_BODY_FALL: f32 = 0.3198;
const TWILL_HOLE = vec2(0.2857, 0.5195);
const TWILL_HOLE_RADII = vec2(0.107, 0.2006);
const TWILL_HOLE_SLANT: f32 = -1.0714;
const TWILL_HOLE_DEPTH: f32 = 0.6828;
const TWILL_DISORDER_REACH: f32 = 3.0;
const TWILL_DISORDER_WAVES: u32 = 4u;
const TWILL_ACROSS_SALT: u32 = 0x1F83D9ABu;
const TWILL_DOWN_SALT: u32 = 0x5BE0CD19u;

// The noise family's opcode and family words (NOISE_OPCODE in gpu_composite_looks.rs, LookLowering::of in gpu_composite_looks/look_lowering.rs)
const LOOK_NOISE: u32 = 85u;
const NOISE_STYLE: u32 = 1u;
const NOISE_DETAIL: u32 = 2u;
const NOISE_STRETCH: u32 = 3u;
const NOISE_SHARPNESS: u32 = 3u;
const NOISE_RIDGED: u32 = 1u;

// Smooth noise's drawing values (the constants of smooth_noise.rs; its counts' range is PatternLook::SMOOTH_NOISE_COUNTS)
const SMOOTH_ROUGHNESS: f32 = 0.5;
const SMOOTH_GAIN: f32 = 1.3;
const SMOOTH_MOST_LAYERS: u32 = 8u;
const SMOOTH_MOST_SQUASHED: u32 = 128u;
const LAYER_SEED_STRIDE: u32 = 31u;

// Ridged noise's drawing values (the RIDGE_* constants of smooth_noise.rs)
const RIDGE_FOLD: f32 = 3.2;
const RIDGE_MIDDLE: f32 = 0.6;
const RIDGE_GAIN: f32 = 0.8;
const RIDGE_SOFTEST_POWER: f32 = 1.0;
const RIDGE_POWER_RANGE: f32 = 0.8;

// The cell fields' opcode and family words (CELL_FIELDS_OPCODE in gpu_composite_looks.rs, LookLowering::of in gpu_composite_looks/look_lowering.rs)
const LOOK_CELL_FIELDS: u32 = 86u;
const CELL_FIELDS_STYLE: u32 = 1u;
const CELL_FIELDS_DETAIL: u32 = 2u;
const CELL_FIELDS_ROUNDNESS: u32 = 3u;
const CELL_FIELDS_VARIATION: u32 = 4u;
const CELL_FIELDS_DEPTH: u32 = 2u;
const CELL_FIELDS_DENTS: u32 = 1u;

// Hammered's drawing values (the constants of hammered.rs)
const DENTS: u32 = 55u;
const DENT_JITTER: f32 = 0.6;
const DENT_RADIUS: f32 = 1.0;
const DENT_SMALLEST: f32 = 0.95;
const DENT_SIZE_SPREAD: f32 = 0.1;
const DENT_SURFACE: f32 = 0.85;
const DENT_DEEPEST: f32 = 1.2;
const DENT_WAVINESS: f32 = 0.08;
const DENT_WAVE_LAYERS: u32 = 2u;
const DENT_WAVE_SALT: u32 = 9u;
const DENT_WAVE_FIRST_WEIGHT: f32 = 0.5;
const DENT_WAVE_LAYER_WEIGHT: f32 = 0.5;

// Domed cells' drawing values (the constants of domed_cells.rs; its layers' range is PatternLook::DOMED_CELLS_DETAIL)
const DOME_RADIUS: f32 = 0.95;
const DOME_SHARPEST_TIP: f32 = 0.02;
const DOME_ROUNDEST_TIP: f32 = 1.0;
const DOME_JITTER: f32 = 0.9;
const DOME_LAYER_WEIGHT: f32 = 0.5;
const DOME_MOST_LAYERS: u32 = 5u;

// The strands' opcode and family words (STRANDS_OPCODE in gpu_composite_looks.rs, LookLowering::of in gpu_composite_looks/look_lowering.rs)
const LOOK_STRANDS: u32 = 87u;
const STRANDS_STYLE: u32 = 1u;
const FUR_FLOW: u32 = 2u;
const FUR_WAVINESS: u32 = 3u;
const STRANDS_BRUSHED: u32 = 1u;
const BRUSHED_LENGTH: u32 = 2u;
const BRUSHED_ROWS: u32 = 3u;
const BRUSHED_VERTICAL: u32 = 4u;

// Brushed's drawing values (the constants of brushed.rs; its rows' range is PatternLook::BRUSHED_ROWS)
const BRUSHED_MOST_KNOTS: f32 = 512.0;
const BRUSHED_SHIFT_SALT: u32 = 0x3Au;
const FUR_FLOW_FLOWING: u32 = 1u;
const FUR_FLOW_PARTED: u32 = 2u;

// Fur's drawing values (the constants of fur.rs)
const FUR_CELLS = vec2<u32>(30u, 2u);
const FUR_STRANDS_PER_CELL: u32 = 6u;
const FUR_LENGTH: f32 = 0.95;
const FUR_SHORTEST: f32 = 0.6;
const FUR_LENGTH_SPREAD: f32 = 0.4;
const FUR_HALF_WIDTH: f32 = 0.16;
const FUR_TAPER: f32 = 0.8;
const FUR_SLANT: f32 = 1.6;
const FUR_CURL: f32 = 0.6;
const FUR_BRIGHTNESS: f32 = 1.0;
const FUR_FLOOR: f32 = 0.1;
const FUR_FADE_POWER: f32 = 0.35;
const FUR_STRAIGHT_REACH: f32 = 0.05;
const FUR_STRAIGHT_WAVES: u32 = 3u;
const FUR_FLOWING_REACH: f32 = 0.6;
const FUR_FLOWING_WAVES = vec2<u32>(1u, 2u);
const FUR_PARTINGS: f32 = 2.0;
const FUR_MOST_PARTED: f32 = 0.95;
const FUR_SLOPE_STEP: f32 = 1e-3;
const FUR_NARROWEST: f32 = 0.05;
const FUR_WARP_SALT: u32 = 0x5Fu;
const FUR_SLANT_SALT: u32 = 0x3Au;

// The moss family's opcode and family words (MOSS_OPCODE in gpu_composite_looks.rs, LookLowering::of in gpu_composite_looks/look_lowering.rs)
const LOOK_MOSS: u32 = 88u;
const MOSS_STYLE: u32 = 1u;
const MOSS_FIRST: u32 = 2u;
const MOSS_SECOND: u32 = 3u;
const MOSS_THIRD: u32 = 4u;
const MOSS_SKIN_PORES: u32 = 1u;

// Moss's drawing values (the constants of moss.rs; the warp salts are camouflage.rs's)
const CAMO_WARP_ACROSS_SALT: u32 = 1001u;
const CAMO_WARP_DOWN_SALT: u32 = 2002u;
const CAMO_WARP_ROUGHNESS: f32 = 0.5;
const FINE_GRAIN_SALT: u32 = 9001u;
const FINE_GRAIN_ROUGHNESS: f32 = 0.6;
const FINE_GRAIN_SHIFT: f32 = 0.25;
const CLUMP_JITTER: f32 = 0.8;
const BLOB_PRESENCE_SPREAD: f32 = 7.0;
const BLOB_SIZE_SPREAD: f32 = 13.0;
const BLOB_TONE_SPREAD: f32 = 29.0;
const CLUMP_CELLS = array<u32, 3>(4u, 8u, 16u);
const CLUMP_DENSITIES = array<f32, 3>(0.9, 0.9, 0.85);
const CLUMP_SMALLEST = array<f32, 3>(0.35, 0.35, 0.3);
const CLUMP_LARGEST = array<f32, 3>(0.7, 0.65, 0.6);
const CLUMP_SKEW: f32 = 1.2;
const CLUMP_LAYER_DIMMING: f32 = 0.12;
const TEAR_CELLS: u32 = 32u;
const TEAR_LAYERS: u32 = 2u;
const TEAR: f32 = 0.9;
const MASS_ROUGHNESS: f32 = 0.6;
const TEAR_ROUGHNESS: f32 = 0.6;
const UNDERSIDE: f32 = 0.55;
const CLUMP_DARKEST: f32 = 0.45;
const MASS_CELLS: u32 = 2u;
const MASS_LAYERS: u32 = 6u;
const MASS_SQUASH: u32 = 2u;
const MASS_HARDNESS: f32 = 30.0;
const MASS_COVERAGE_REACH: f32 = 3.0;
const MOSS_GRAIN_CELLS: u32 = 64u;
const MOSS_GRAIN_LAYERS: u32 = 2u;
const MOSS_GRAIN: f32 = 1.2;
const SPECK_CELLS: u32 = 256u;
const SPECK_LAYERS: u32 = 1u;
const SPECK_FROM: f32 = 0.6;
const SPECK_HARDNESS: f32 = 8.0;
const SPECK_TONE: f32 = 0.3;
const SPECK_BARE: f32 = 0.2;
const HOLE_CELLS: u32 = 128u;
const HOLE_LAYERS: u32 = 2u;
const HOLE_BELOW: f32 = 0.45;
const HOLE_HARDNESS: f32 = 10.0;
const HOLE_DEPTH: f32 = 0.9;
const MOSS_GROUND: f32 = 0.03;
const MOSS_GROUND_GRAIN: f32 = 0.14;
const CLUMP_FLOOR: f32 = 0.15;
const CLUMP_LIGHT: f32 = 1.9;
const MASS_SALT: u32 = 5u;
const TEAR_SALT: u32 = 3u;
const CLUMP_SALT: u32 = 101u;
const MOSS_GRAIN_SALT: u32 = 7u;
const SPECK_SALT: u32 = 8u;
const HOLE_SALT: u32 = 9u;

// Skin pores' drawing values (the constants of moss/skin_pores.rs)
const CREASE_CELLS = array<u32, 3>(14u, 24u, 40u);
const CREASE_DEPTHS = array<f32, 3>(1.0, 0.8, 0.6);
const CREASE_JITTER: f32 = 0.9;
const CREASE_WIDTH: f32 = 0.12;
const DEEPEST_CREASES: f32 = 1.3;
const CREASE_WARP: f32 = 0.06;
const CREASE_WARP_CELLS: u32 = 4u;
const CREASE_WARP_LAYERS: u32 = 2u;
const CREASE_WARP_ROUGHNESS: f32 = 0.5;
const CREASE_WOBBLE: f32 = 0.01;
const CREASE_WOBBLE_CELLS: u32 = 48u;
const CREASE_BREAK_CELLS: u32 = 10u;
const CREASE_BREAK_BELOW: f32 = 0.1;
const CREASE_BREAK_HARDNESS: f32 = 4.0;
const CREASE_GRAIN_FLOOR: f32 = 0.1;
const CREASE_GRAIN_REACH: f32 = 1.8;
const SHADE_NETWORK: u32 = 0u;
const PORE_NETWORK: u32 = 1u;
const PORE_CREASE_REACH: f32 = 0.3;
const PORE_CELLS: u32 = 44u;
const PORE_JITTER: f32 = 0.6;
const PORE_SMALLEST: f32 = 0.25;
const PORE_LARGEST: f32 = 0.34;
const PORE_SKEW: f32 = 1.0;
const SHALLOWEST_PORE: f32 = 0.5;
const CELL_SHADE: f32 = 0.06;
const CELL_SHADE_FADE: f32 = 0.3;
const SKIN_MIDDLE: f32 = 0.5;
const SKIN_MOTTLING: f32 = 0.42;
const SKIN_GRAIN: f32 = 0.8;
const SKIN_CREASE_DEPTH: f32 = 0.3;
const SKIN_PORE_DEPTH: f32 = 0.5;
const MOTTLING_LAYERS: u32 = 4u;
const MOTTLING_ROUGHNESS: f32 = 0.6;
const SKIN_GRAIN_CELLS: u32 = 192u;
const SKIN_GRAIN_LAYERS: u32 = 2u;
const CREASE_WARP_ACROSS_SALT: u32 = 1006u;
const CREASE_WARP_DOWN_SALT: u32 = 2007u;
const CREASE_WOBBLE_ACROSS_SALT: u32 = 61u;
const CREASE_WOBBLE_DOWN_SALT: u32 = 62u;
const CREASE_BREAK_SALT: u32 = 77u;
const SKIN_GRAIN_SALT: u32 = 7u;
const MOTTLING_SALT: u32 = 9u;
const PORES_SALT: u32 = 101u;

// The salts and strides of a lattice feature's hash (pattern_look::lattice_feature)
const FEATURE_SEED_SALT: u32 = 0xC2B2AE35u;
const FEATURE_SEED_STRIDE: u32 = 7u;
const FEATURE_INDEX_STRIDE: u32 = 0x9E37u;

// The tile looks' opcode and family words (GEO_OPCODE in gpu_composite_looks.rs, LookLowering::of in gpu_composite_looks/look_lowering.rs)
const LOOK_GEO: u32 = 89u;
const GEO_STYLE: u32 = 1u;
const GEO_FIRST: u32 = 2u;
const GEO_TILES: u32 = 0u;
const GEO_BRICKS: u32 = 1u;
const GEO_RANDOM_TILES: u32 = 2u;
const GEO_HEXAGONS: u32 = 3u;
const GEO_TREAD_PLATE: u32 = 4u;
const GEO_CHECKER: u32 = 5u;
const GEO_STRIPES: u32 = 6u;
const GEO_HALFTONE_DOTS: u32 = 7u;
const GEO_WAVE_SCALES: u32 = 8u;
const GEO_GRADIENT: u32 = 9u;
const GEO_ROUND_GRADIENT: u32 = 10u;
const GEO_DIGITAL_CAMO: u32 = 11u;

// Digital camo's drawing values (the constants of digital_camo.rs)
const CAMO_DARK: f32 = 0.318;
const CAMO_GROUND: f32 = 0.44;
const CAMO_LIGHT: f32 = 0.659;
const CAMO_LAYER_SIZES: array<f32, 4> = array(1.0, 1.0, 0.5, 0.5);
const CAMO_LAYER_DRAWN: array<u32, 4> = array(256u, 256u, 230u, 230u);
const CAMO_LAYER_SEED_STRIDE: u32 = 1013u;
const CAMO_HASH_SEED_SALT: u32 = 0x2545F491u;
const CAMO_HASH_SEED_STRIDE: u32 = 131u;
const CAMO_SIZE_BITS: u32 = 16u;

// The board looks' opcode and family words (PLANKS_OPCODE in gpu_composite_looks.rs, LookLowering::of in gpu_composite_looks/look_lowering.rs)
const LOOK_PLANKS: u32 = 90u;
const PLANKS_STYLE: u32 = 1u;
const PLANKS_FIRST: u32 = 2u;
const PLANKS_STRIPS: u32 = 0u;
const PLANKS_HERRINGBONE: u32 = 1u;

// The print looks' opcode and family words (PRINTS_OPCODE in gpu_composite_looks.rs, LookLowering::of in gpu_composite_looks/look_lowering.rs)
const LOOK_PRINTS: u32 = 91u;
const PRINTS_STYLE: u32 = 1u;
const PRINTS_FIRST: u32 = 2u;
const PRINTS_GOOSE_EYE: u32 = 0u;
const PRINTS_BROCADE: u32 = 1u;
const PRINTS_HOUNDSTOOTH: u32 = 2u;
const PRINTS_CHEVRON: u32 = 3u;

// Knit's opcode and words (KNIT_OPCODE in gpu_composite_looks.rs, LookLowering::of in gpu_composite_looks/look_lowering.rs)
const LOOK_KNIT: u32 = 92u;
const KNIT_FUZZ: u32 = 1u;
const KNIT_SLANT: u32 = 2u;
const KNIT_WANDER: u32 = 3u;
const KNIT_WANDER_ACROSS: f32 = 2.0;
const KNIT_WANDER_DOWN: f32 = 0.6;
const KNIT_WANDER_FINER_WEIGHT: f32 = 0.5;
const KNIT_WANDER_CELL: vec2<u32> = vec2(5u, 16u);
const KNIT_WANDER_THICKNESS: f32 = 0.35;
const KNIT_WANDER_TONE: f32 = 0.25;
const KNIT_LEG_THICKNESS: f32 = 2.0;
const KNIT_WANDER_SALTS: vec3<u32> = vec3(401u, 409u, 419u);

// Knit's drawing values (the constants of knit.rs)
const KNIT_ROWS_PER_COLUMN: f32 = 2.0;
const KNIT_LEG_EDGE: f32 = 0.3;
const KNIT_LEG_RISE: f32 = 0.7;
const KNIT_LEG_REACH: f32 = 0.92;
const KNIT_LEG_START: f32 = 0.04;
const KNIT_LEG_SHARPNESS: f32 = 0.45;
const KNIT_TWIST: f32 = 0.12;
const KNIT_TWIST_ALONG: f32 = 3.0;
const KNIT_TWIST_ACROSS: f32 = 2.5;
const KNIT_STITCH_TONE_BASE: f32 = 0.85;
const KNIT_STITCH_TONE_SPREAD: f32 = 0.3;
const KNIT_TONE: f32 = 0.33;
const KNIT_CONTRAST: f32 = 0.7;
const KNIT_MIDDLE_HEIGHT: f32 = 0.55;
const KNIT_FUZZ_FLATTENS: f32 = 0.35;
const KNIT_FIBRE_BRIGHTNESS: f32 = 0.4;
const KNIT_FLUFF: f32 = 0.06;
const KNIT_LEG_FIBRE: f32 = 0.8;
const KNIT_LEG_FIBRE_THINNESS: f32 = 0.8;
const KNIT_HAIR_THINNESS: f32 = 0.9;
const KNIT_HAIR_SHOWS_FROM: f32 = 0.45;
const KNIT_HAIR_FADE: f32 = 6.0;
const KNIT_LEG_FIBRE_CELLS: vec2<u32> = vec2<u32>(2u, 5u);
const KNIT_HAIR_CELLS: u32 = 3u;
const KNIT_HAIR_MASK_CELLS: u32 = 4u;
const KNIT_FLUFF_CELLS: u32 = 3u;
const KNIT_LEG_FIBRE_SALT: u32 = 101u;
const KNIT_HAIR_SALT: u32 = 131u;
const KNIT_HAIR_MASK_SALT: u32 = 211u;
const KNIT_FLUFF_SALT: u32 = 7u;

// The print looks' drawing values (the constants of prints.rs)
const MOTIF_SHIFT: vec2<f32> = vec2<f32>(1.0 / 3000.0, 1.0 / 7000.0);
const GOOSE_EYE_THREADS: f32 = 32.0;
const BROCADE_THREADS: f32 = 32.0;
const HOUNDSTOOTH_THREADS: f32 = 16.0;
const CHEVRON_THREADS: u32 = 2u;
const THREAD_GAP: f32 = 0.55;
const SHADED_DARK: f32 = 0.12;
const SHADED_RANGE: f32 = 0.8;
const THREAD_CROWN_POWER: f32 = 0.6;
const THREAD_END: f32 = 0.75;
const THREAD_SWELL: f32 = 0.25;
const BAND_PHASE: f32 = 0.16;
const GOOSE_EYE_LINE: f32 = 0.03;
const CORNER_DIAMOND: f32 = 0.25;
const EDGE_DIAMOND: f32 = 0.1;

// The board looks' drawing values (the constants of planks.rs)
const RING_BEND: f32 = 0.132;
const GRAIN_FIBRES: f32 = 0.5;
const GRAIN_PATCHES: f32 = 0.15;
const GRAIN_UNDERTONE: f32 = 0.3;
const GRAIN_BEND_CELLS = array<vec2<u32>, 3>(vec2(4u, 1u), vec2(12u, 2u), vec2(24u, 3u));
const GRAIN_BEND_WEIGHTS = vec3(1.0, 0.5, 0.25);
const GRAIN_BEND_SALTS = vec3(1u, 2u, 3u);
const GRAIN_FIBRE_CELLS = array<vec2<u32>, 3>(vec2(256u, 24u), vec2(512u, 40u), vec2(128u, 8u));
const GRAIN_FIBRE_WEIGHTS = vec3(1.0, 0.8, 0.5);
const GRAIN_FIBRE_SALTS = vec3(6u, 7u, 8u);
const GRAIN_PATCH_CELLS = array<vec2<u32>, 3>(vec2(4u, 1u), vec2(8u, 2u), vec2(16u, 3u));
const GRAIN_PATCH_WEIGHTS = vec3(1.0, 0.5, 0.3);
const GRAIN_PATCH_SALTS = vec3(10u, 11u, 12u);
const GRAIN_PORE_CELLS = vec2(300u, 8u);
const GRAIN_PORE_SALT: u32 = 9u;
const GRAIN_GRIT_CELLS = vec2(768u, 256u);
const GRAIN_GRIT_SALT: u32 = 13u;
const GRAIN_FIBRE_CONTRAST: f32 = 2.4;
const GRAIN_FIBRE_BRIGHTEST: f32 = 1.5;
const GRAIN_PORE_FROM: f32 = 0.25;
const GRAIN_PORE_RAMP: f32 = 0.05;
const GRAIN_PORE_DEPTH: f32 = 0.8;
const GRAIN_PATCH_FIBRES: f32 = 0.1;
const GRAIN_LIGHT_PATCH_FROM: f32 = 0.06;
const GRAIN_LIGHT_PATCH_RAMP: f32 = 0.06;
const GRAIN_LIGHT_PATCH_FIBRE: f32 = 0.7;
const GRAIN_DARK_PATCH_FROM: f32 = -0.3;
const GRAIN_DARK_PATCH_RAMP: f32 = 0.12;
const GRAIN_DARK_PATCH_DEPTH: f32 = 0.75;
const GRAIN_GRIT_FLOOR: f32 = 0.7;
const GRAIN_GRIT_STRENGTH: f32 = 1.2;
const GRAIN_UNDERTONE_FLOOR: f32 = 0.3;
const GRAIN_UNDERTONE_FIBRE: f32 = 0.9;
const GRAIN_RING_TONE: f32 = 0.75;
const GRAIN_RING_FLOOR: f32 = 0.4;
const GRAIN_RING_FIBRE: f32 = 0.6;
const STRIP_RINGS: f32 = 40.0;
const HERRINGBONE_RINGS: f32 = 48.0;
const GRAIN_SHIFT = vec2(7.0, 5.0);
const DARKEST_WOOD: f32 = 0.18;
const WOOD_RANGE: f32 = 0.95;
const BOARD_TONE_SPREAD: f32 = 0.6;
const JOINT_TONE: f32 = 0.05;
const JOINT_JITTER: f32 = 0.3;
const GRAIN_SALT: u32 = 17u;
const STAGGER_SALT: u32 = 0x51u;
const JOINT_SALT: u32 = 0x77u;
const BOARD_SALT: u32 = 0x3Cu;
const PLANK_SALT: u32 = 0x2Bu;
const VERTICAL_PLANKS: i32 = 4096;

// The line, dot and ramp looks' drawing values (the constants of line_looks.rs) and their choices' words (HalftoneTone, RampDirection)
const SMALLEST_DOT: f32 = 0.008;
const CLOUDY_CYCLES: u32 = 3u;
const CLOUDY_LAYERS: u32 = 3u;
const CLOUDY_GAIN: f32 = 2.2;
const CLOUDY_SEED_STRIDE: u32 = 31u;
const SCALE_ROW: f32 = 0.25;
const SCALE_RADIUS: f32 = 0.5;
const SCALE_ROWS_REACHING: i32 = 2;
const SCALE_EDGE: f32 = 0.02;
const SCALE_LIGHT: f32 = 0.92;
const SCALE_DARK: f32 = 0.12;
const HALFTONE_RAMP: u32 = 0u;
const HALFTONE_MIRRORED: u32 = 1u;
const RAMP_UP: u32 = 0u;
const RAMP_LEFT: u32 = 3u;
const RAMP_DOWN: u32 = 2u;

// The tile looks' drawing values (the constants of tile_looks.rs)
const GEO_NARROWEST_RAMP: f32 = 1.5e-2;
const GEO_SQRT_3: f32 = 1.7320508;
const GEO_HEXAGON_ROW: f32 = 0.8660254;
const SPLIT_CHANCES = array<f32, 4>(0.2, 0.35, 0.3, 0.3);
const RANDOM_TILE_CELLS: u32 = 2u;
const JOINT_REACH: f32 = 0.45;
const VERTICAL_JOINT: u32 = 1u;
const HORIZONTAL_JOINT: u32 = 2u;
const SPLIT_LEVEL_STRIDE: u32 = 16u;
const LONGER_SIDE: f32 = 1.3;
const CUT_FROM: f32 = 0.3;
const CUT_SPREAD: f32 = 0.4;
const CUT_SALT: u32 = 101u;
const TILE_TONE_SALT: u32 = 202u;
const TILE_TONE_INDEX: u32 = 7919u;
const BAR_SPACING: f32 = 2.2;
const BAR_REACH: f32 = 0.7;
const BAR_MARGIN: f32 = 0.06;
const SHORTEST_BAR: f32 = 0.05;
const TREAD_CELLS: f32 = 2.0;
const PLATE_GRAIN_CELLS: u32 = 4u;

// Camouflage's opcode and words (CAMOUFLAGE_OPCODE in gpu_composite_looks.rs, LookLowering::of in gpu_composite_looks/look_lowering.rs)
const LOOK_CAMOUFLAGE: u32 = 93u;
const CAMOUFLAGE_COVERAGE: u32 = 1u;
const CAMOUFLAGE_WOBBLE: u32 = 2u;

// Camouflage's drawing values (the constants of camouflage.rs)
const CAMO_TONES: array<f32, 4> = array<f32, 4>(0.337, 0.22, 0.369, 0.506);
const CAMO_CUT_OFFSETS: array<f32, 3> = array<f32, 3>(0.59, 0.83, 0.97);
const CAMO_LAYERS: u32 = 3u;
const CAMO_ROUGHNESS: f32 = 0.45;
const CAMO_WARP_CELLS: u32 = 2u;
const CAMO_WARP_LAYERS: u32 = 2u;
const CAMO_CUT_SPREAD: f32 = 0.0937;
const CAMO_COVERAGE_REACH: f32 = 1.6;
const CAMO_FIELD_SALT: u32 = 101u;

// f32 π and τ, as std::f32::consts
const LOOK_PI: f32 = 3.1415927;
const LOOK_TAU: f32 = 6.2831855;

// Farther than any cell point or edge a search finds: the start of a nearest search
const LOOK_UNREACHED: f32 = 1e30;

// The farthest point (in repeats) a look is drawn at, as pattern_look::FARTHEST
const LOOK_FARTHEST: f32 = 1048576.0;

// Turned cells per period past which turned_gradient never repeats (noise::turned_gradient's LONGEST_PERIOD)
const TURNED_LONGEST_PERIOD: u32 = 0x0FFFFFFFu;

// Disorder's two waves, one per axis (the salts of pattern_look::disordered)
const DISORDER_ACROSS_SALT: u32 = 0x6A09E667u;
const DISORDER_DOWN_SALT: u32 = 0xBB67AE85u;

// Word `index` of the look's record, whose offset high.w holds
fn look_word(layer: Operation, index: u32) -> u32 {
    return srgb[u32(layer.high.w) + index];
}

// Word `index` of the look's record, stored as f32 bits
fn look_float(layer: Operation, index: u32) -> f32 {
    return bitcast<f32>(look_word(layer, index));
}

// The repeats after which the look meets itself, 0 when it never does (PERIOD_WORD)
fn look_period(layer: Operation) -> u32 {
    return look_word(layer, 0u);
}

// Whether `v` is NaN, by its bits (a compiler may assume floats compare equal to themselves)
fn look_is_nan(v: f32) -> bool {
    return (bitcast<u32>(v) & 0x7fffffffu) > 0x7f800000u;
}

// `period` times `factor`, or 0 (never repeats) where that is past i32 as on the CPU
fn look_lattice_period(period: u32, factor: u32) -> u32 {
    if period == 0u || factor > 0x7fffffffu / period {
        return 0u;
    }

    return period * factor;
}

// A random gradient of up to √2 reaches about ±0.7 at a cell's middle (noise.rs OUTPUT_SPREAD)
const GRADIENT_OUTPUT_SPREAD: f32 = 0.7;

// One corner's gradient of tiled_gradient at `offset` from it
fn tiled_gradient_corner(corner: vec2<i32>, seed: u32, offset: vec2<f32>) -> f32 {
    let bits = bitcast<vec2<u32>>(corner);
    let hash = pcg3d(vec3(bits.x ^ (seed * 0x27D4EB2Fu), bits.y, seed));
    let gradient = vec2<f32>(hash.xy) / 4294967296.0 * 2.0 - 1.0;
    return gradient.x * offset.x + gradient.y * offset.y;
}

// Gradient noise on a plane in about 0..1 that repeats every `period` lattice cells (0: never), as noise::tiled_gradient
fn tiled_gradient(p: vec2<f32>, period: u32, seed: u32) -> f32 {
    return tiled_gradient_by_axis(p, vec2(period), seed);
}

// tiled_gradient repeating every `periods.x` lattice cells across and `periods.y` down (0: never), as noise::tiled_gradient_by_axis
fn tiled_gradient_by_axis(p: vec2<f32>, periods: vec2<u32>, seed: u32) -> f32 {
    let base = floor(p);
    let f = p - base;
    let s = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);

    // The next lattice line is one further on, or the first again where the period ends
    var first = vec2<i32>(base);
    var next = first + 1;
    for (var axis = 0u; axis < 2u; axis++) {
        if periods[axis] > 0u && periods[axis] <= 0x7fffffffu {
            let length = i32(periods[axis]);
            first[axis] = ((first[axis] % length) + length) % length;
            next[axis] = select(first[axis] + 1, 0, first[axis] + 1 == length);
        }
    }

    let top = lerp(tiled_gradient_corner(first, seed, f), tiled_gradient_corner(vec2(next.x, first.y), seed, f - vec2(1.0, 0.0)), s.x);
    let bottom = lerp(tiled_gradient_corner(vec2(first.x, next.y), seed, f - vec2(0.0, 1.0)), tiled_gradient_corner(next, seed, f - 1.0), s.x);
    return clamp(lerp(top, bottom, s.y) / GRADIENT_OUTPUT_SPREAD * 0.5 + 0.5, 0.0, 1.0);
}

// tiled_gradient on a lattice turned by `asked_turn` brought into -2..=2, still repeating every `period` unturned cells (0: never), as noise::turned_gradient
fn turned_gradient(p: vec2<f32>, asked_turn: vec2<i32>, period: u32, seed: u32) -> f32 {
    let turn = clamp(asked_turn, vec2(-2), vec2(2));
    let t = vec2<f32>(turn);
    let q = vec2(t.x * p.x + t.y * p.y, -t.y * p.x + t.x * p.y);
    let base = floor(q);
    let f = q - base;
    let s = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);

    // A corner is brought into one cell of the periods' lattice, spanned by period * (a, -b) and period * (b, a)
    let squared = u32(turn.x * turn.x + turn.y * turn.y);
    let tiles = period > 0u && squared > 0u && period <= TURNED_LONGEST_PERIOD / squared;
    let first = vec2<i32>(base);
    var corners = array<vec2<i32>, 4>(first, first + vec2(1, 0), first + vec2(0, 1), first + 1);
    if tiles {
        let whole = i32(period);
        let length = i32(period * squared);
        for (var k = 0u; k < 4u; k++) {
            let c = ((corners[k] % length) + length) % length;
            let along = floor_div(turn.x * c.x - turn.y * c.y, length);
            let across = floor_div(turn.y * c.x + turn.x * c.y, length);
            corners[k] = c - whole * vec2(along * turn.x + across * turn.y, across * turn.x - along * turn.y);
        }
    }

    let top = lerp(tiled_gradient_corner(corners[0], seed, f), tiled_gradient_corner(corners[1], seed, f - vec2(1.0, 0.0)), s.x);
    let bottom = lerp(tiled_gradient_corner(corners[2], seed, f - vec2(0.0, 1.0)), tiled_gradient_corner(corners[3], seed, f - 1.0), s.x);
    return clamp(lerp(top, bottom, s.y) / GRADIENT_OUTPUT_SPREAD * 0.5 + 0.5, 0.0, 1.0);
}

// `value` divided by a positive `length`, rounded down (i32::div_euclid)
fn floor_div(value: i32, length: i32) -> i32 {
    let quotient = value / length;
    return select(quotient, quotient - 1, value % length < 0);
}

// The cloud stack (CloudOctaves::value after pattern_look::disordered): the Clouds family and Fine noise
fn look_clouds(layer: Operation, p: vec2<f32>) -> f32 {
    let seed = layer.ids.z;
    let period = look_period(layer);
    var point = p;
    let reach = look_float(layer, CLOUDS_REACH);
    if reach > 0.0 {
        let wave = vec2(tiled_gradient(p, period, seed ^ DISORDER_ACROSS_SALT), tiled_gradient(p, period, seed ^ DISORDER_DOWN_SALT)) * 2.0 - 1.0;
        point = p + wave * reach;
    }

    let persistence = look_float(layer, CLOUDS_PERSISTENCE);
    let per_doubling = max(look_word(layer, CLOUDS_LAYERS_PER_DOUBLING), 1u);
    var sum = 0.0;
    var amplitude = 1.0;
    var total = 0.0;
    var frequency = look_word(layer, CLOUDS_BASE_FREQUENCY);
    for (var index = 0u; index < look_word(layer, CLOUDS_LAYERS); index++) {
        if index > 0u && index % per_doubling == 0u {
            amplitude *= persistence;
            frequency = select(0xffffffffu, frequency * 2u, frequency <= 0x7fffffffu);
        }

        // Each layer gets its own seed so their lattices don't line up
        let at = point * f32(frequency) + CLOUDS_OFFSETS[index % 4u];
        sum += amplitude * turned_gradient(at, CLOUDS_TURNS[index % 4u], look_lattice_period(period, frequency), seed + index * CLOUDS_LAYER_SEED_STRIDE);
        total += amplitude;
    }

    let average = sum / total;
    let raised = select(0.0, pow(average, look_float(layer, CLOUDS_GAMMA)), average > 0.0);
    let toned = (raised - look_float(layer, CLOUDS_RAISED_MEAN)) / look_float(layer, CLOUDS_RAISED_SPREAD);
    return clamp(look_float(layer, CLOUDS_MEAN) + toned * look_float(layer, CLOUDS_SPREAD), 0.0, 1.0);
}

// Random 0..1 value of an integer lattice cell, as noise::cell_hash
fn look_cell_hash(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    return f32(pcg3d(vec3(bitcast<u32>(x) ^ (seed * 0x9E3779B9u), bitcast<u32>(y), bitcast<u32>(z))).x) / 4294967296.0;
}

// `index` of a lattice brought into 0..period when it repeats every `period` cells (0: never), as pattern_look::wrap
fn look_wrap(index: i32, period: u32) -> i32 {
    if period == 0u || period > 0x7fffffffu {
        return index;
    }

    let length = i32(period);
    return ((index % length) + length) % length;
}

// x * x * (3 - 2x) of `value` from `start` to `end`, as organic::smoothstep
fn look_smoothstep(start: f32, end: f32, value: f32) -> f32 {
    let t = clamp((value - start) / (end - start), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// `base` to the power `exponent`, 0 at 0 as on the CPU
fn look_power(base: f32, exponent: f32) -> f32 {
    return select(0.0, pow(base, exponent), base > 0.0);
}

// The nearest edge of a cell (CellEdge): its distance from the point, and the wrapped neighbour it parts the cell from
struct LookCellEdge {
    distance: f32,
    other: vec2<i32>,
}

// A random value 0..1 of the edge between cells `first` and `second`, the same from either (CellEdge::random)
fn look_edge_random(first: vec2<i32>, second: vec2<i32>, seed: u32) -> f32 {
    let first_lower = first.x < second.x || (first.x == second.x && first.y <= second.y);
    let low = select(second, first, first_lower);
    let high = select(first, second, first_lower);
    return look_cell_hash(low.x * EDGE_PAIR_STRIDE + high.x, low.y * EDGE_PAIR_STRIDE + high.y, EDGE_SALT, seed);
}

// The scattered cell nearest a point (ScatteredCell): the offset to its point, its wrapped lattice position, its own random value and its place among the searched points
struct LookScatteredCell {
    offset: vec2<f32>,
    cell: vec2<i32>,
    own: f32,
    index: i32,
}

// The cell nearest `point` among points scattered wider than their lattice cells, as ScatteredCell::find; fills `offsets` and `cells`
fn look_scattered_cell(point: vec2<f32>, seed: u32, period: u32, offsets: ptr<function, array<vec2<f32>, SCATTER_POINTS>>, cells: ptr<function, array<vec2<i32>, SCATTER_POINTS>>) -> LookScatteredCell {
    let base = floor(point);
    let inside = point - base;
    let lattice = vec2<i32>(base);
    var nearest = LookScatteredCell(vec2(0.0), vec2(0), 0.0, 0);
    var nearest_squared = LOOK_UNREACHED;
    for (var down = -SCATTER_REACH; down <= SCATTER_REACH; down++) {
        for (var across = -SCATTER_REACH; across <= SCATTER_REACH; across++) {
            let cell = vec2(look_wrap(lattice.x + across, period), look_wrap(lattice.y + down, period));
            let feature = look_lattice_feature(cell, seed, vec2(0u), 0u);
            let offset = vec2(
                f32(across) + 0.5 + SCATTER_JITTER * (feature.x - 0.5) - inside.x,
                f32(down) + 0.5 + SCATTER_JITTER * (feature.y - 0.5) - inside.y,
            );
            let index = (down + SCATTER_REACH) * (2 * SCATTER_REACH + 1) + across + SCATTER_REACH;
            (*offsets)[index] = offset;
            (*cells)[index] = cell;
            let squared = offset.x * offset.x + offset.y * offset.y;
            if squared < nearest_squared {
                nearest_squared = squared;
                nearest = LookScatteredCell(offset, cell, feature.z, index);
            }
        }
    }
    return nearest;
}

// The nearest edge of `nearest`'s cell among the points it was chosen from, as ScatteredCell::edge
fn look_scattered_edge(nearest: LookScatteredCell, offsets: ptr<function, array<vec2<f32>, SCATTER_POINTS>>, cells: ptr<function, array<vec2<i32>, SCATTER_POINTS>>) -> LookCellEdge {
    var distance = LOOK_UNREACHED;
    var other = nearest.cell;
    for (var index = 0; index < SCATTER_POINTS; index++) {
        if index == nearest.index {
            continue;
        }

        let offset = (*offsets)[index];
        let between = offset - nearest.offset;
        let length = sqrt(dot(between, between));
        if length > 0.0 {
            let across_edge = dot(0.5 * (nearest.offset + offset), between * (1.0 / length));
            if across_edge < distance {
                distance = across_edge;
                other = (*cells)[index];
            }
        }
    }
    return LookCellEdge(distance, other);
}

// Cells, Cell outlines, Faint cells and Cell patches (CellsLook::value)
fn look_cells(layer: Operation, point: vec2<f32>) -> f32 {
    let seed = layer.ids.z;
    let period = look_period(layer);
    var offsets: array<vec2<f32>, SCATTER_POINTS>;
    var cells: array<vec2<i32>, SCATTER_POINTS>;
    let nearest = look_scattered_cell(point, seed, period, &offsets, &cells);
    let style = look_word(layer, CELLS_STYLE);
    if style == CELLS_ROUND {
        return clamp(1.0 - CELLS_FALLOFF * dot(nearest.offset, nearest.offset), 0.0, 1.0);
    }

    if style == CELLS_OUTLINES {
        let edge = OUTLINE_HALF_WIDTH + OUTLINE_HALF_WIDTH_PER_STEP * look_float(layer, CELLS_CONTROL);
        return look_smoothstep(edge - OUTLINE_SOFTNESS, edge + OUTLINE_SOFTNESS, look_scattered_edge(nearest, &offsets, &cells).distance);
    }

    if style == CELLS_FAINT {
        let edge = look_scattered_edge(nearest, &offsets, &cells);
        let darkness = look_float(layer, CELLS_CONTROL);
        let own = FAINT_LIGHTEST + FAINT_SPREAD * look_power(look_edge_random(nearest.cell, edge.other, seed), FAINT_CURVE);
        let line = select(own + (1.0 - own) * (2.0 * darkness - 1.0), own * (0.5 + darkness), darkness < 0.5);
        return 1.0 - line * (1.0 - look_smoothstep(FAINT_HALF_WIDTH - FAINT_SOFTNESS, FAINT_HALF_WIDTH + FAINT_SOFTNESS, edge.distance));
    }

    return nearest.own;
}

// Gradient noise of `cells` per repeat at `point` (in repeats), about 0..1, as crumpled_foil::wave
fn foil_wave(point: vec2<f32>, cells: u32, seed: u32, period: u32) -> f32 {
    return tiled_gradient(point * f32(cells), look_lattice_period(period, cells), seed);
}

// The facet point nearest a point (CrumpledFoilFacet): its distance, the second nearest's, its random value and the offset to it
struct FoilFacet {
    first: f32,
    second: f32,
    random: f32,
    offset: vec2<f32>,
}

// The nearest of the jittered points of `cells` per repeat to `point` (in repeats), as CrumpledFoilFacet::nearest
fn foil_facet(point: vec2<f32>, cells: u32, seed: u32, period: u32) -> FoilFacet {
    let lattice_period = look_lattice_period(period, cells);
    let scaled = point * f32(cells);
    let base = floor(scaled);
    let inside = scaled - base;
    let lattice = vec2<i32>(base);
    var first = LOOK_UNREACHED;
    var second = LOOK_UNREACHED;
    var random = 0.0;
    var offset = vec2(0.0);
    for (var down = -1; down <= 1; down++) {
        for (var across = -1; across <= 1; across++) {
            let feature = look_lattice_feature(lattice + vec2(across, down), seed, vec2(lattice_period), 0u);
            let to = vec2(f32(across) + 0.5 + (feature.x - 0.5) - inside.x, f32(down) + 0.5 + (feature.y - 0.5) - inside.y);
            let squared = to.x * to.x + to.y * to.y;
            if squared < first {
                second = first;
                first = squared;
                random = feature.z;
                offset = to;
            } else {
                second = min(second, squared);
            }
        }
    }
    return FoilFacet(sqrt(max(first, 0.0)), sqrt(max(second, 0.0)), random, offset);
}

// Crumpled foil (crumpled_foil::value)
fn look_crumpled_foil(layer: Operation, point: vec2<f32>) -> f32 {
    let seed = layer.ids.z;
    let period = look_period(layer);
    let bend = vec2(foil_wave(point, FOIL_WARP_CELLS, seed ^ FOIL_WARP_SALTS[0], period), foil_wave(point, FOIL_WARP_CELLS, seed ^ FOIL_WARP_SALTS[1], period));
    let fine_bend =
        vec2(foil_wave(point, FOIL_FINE_WARP_CELLS, seed ^ FOIL_WARP_SALTS[2], period), foil_wave(point, FOIL_FINE_WARP_CELLS, seed ^ FOIL_WARP_SALTS[3], period));
    let bent = point + (bend - 0.5) * FOIL_WARP + (fine_bend - 0.5) * FOIL_FINE_WARP;
    let showing = look_smoothstep(FOIL_GRAIN_RANGE.x, FOIL_GRAIN_RANGE.y, foil_wave(point, FOIL_GRAIN_CELLS, seed ^ FOIL_GRAIN_SALT, period));
    let grain = FOIL_GRAIN_FLOOR + (1.0 - FOIL_GRAIN_FLOOR) * showing;

    var sum = 0.0;
    var weights = 0.0;
    for (var index = 0u; index < FOIL_LAYER_COUNT; index++) {
        let facet = foil_facet(bent, FOIL_LAYER_CELLS[index], seed ^ FOIL_LAYER_SALTS[index], period);
        let slope = vec2(fract(facet.random * FOIL_TILT_ACROSS), fract(facet.random * FOIL_TILT_DOWN)) * 2.0 - 1.0;
        var height = facet.random + FOIL_LAYER_TILTS[index] * dot(slope, facet.offset);
        if FOIL_LAYER_CREASES[index] > 0.0 {
            height -= FOIL_LAYER_CREASES[index] * exp(-(facet.second - facet.first) / FOIL_CREASE_WIDTH);
        }
        sum += FOIL_LAYER_WEIGHTS[index] * select(height, (height - 0.5) * grain + 0.5, index >= FOIL_GRAIN_FROM);
        weights += FOIL_LAYER_WEIGHTS[index];
    }

    let raw = sum / weights;
    var tone = FOIL_TONE_KNOTS[0];
    for (var knot = 0u; knot < FOIL_KNOT_COUNT - 1u; knot++) {
        tone += clamp((raw - FOIL_RAW_KNOTS[knot]) / (FOIL_RAW_KNOTS[knot + 1u] - FOIL_RAW_KNOTS[knot]), 0.0, 1.0) * (FOIL_TONE_KNOTS[knot + 1u] - FOIL_TONE_KNOTS[knot]);
    }
    return clamp(tone, 0.0, 1.0);
}

// x - 2 floor(x / 2): x brought into 0..2 like f32::rem_euclid(2.0)
fn weave_rem2(x: f32) -> f32 {
    return x - 2.0 * floor(x * 0.5);
}

// Fabric weave (weave::fabric)
fn weave_fabric(point: vec2<f32>) -> f32 {
    let block = point * FABRIC_BLOCKS;
    let corner = floor(block);
    let inside = block - corner;
    let down = weave_rem2(corner.x + corner.y) < 1.0;
    let across = select(inside.y, inside.x, down);
    let along = select(inside.x, inside.y, down);
    let threads = across * FABRIC_THREADS;
    let from_middle = (threads - trunc(threads) - 0.5) / FABRIC_THREAD_HALF_WIDTH;
    let profile = max(1.0 - from_middle * from_middle, 0.0);
    let end = clamp(min(along, 1.0 - along) / FABRIC_THREAD_END, 0.0, 1.0);
    return profile * (1.0 - (1.0 - end) * (1.0 - end));
}

// A strip's tone `along` its cell, on top of the crossing or not (the tone closure of weave::strips)
fn weave_strip_tone(along: f32, on_top: bool, half: f32, width: f32, sinking: bool) -> f32 {
    let past = abs(along - 0.5) - half;
    if sinking {
        let toward = clamp(past / (1.0 - width), 0.0, 1.0);
        return select(toward, 1.0 - toward, on_top);
    }

    if on_top {
        return 1.0;
    }

    return 1.0 - STRIP_SHADOW_DEPTH * clamp(1.0 - past / STRIP_SHADOW_LENGTH, 0.0, 1.0);
}

// Strip weave (`sinking` false) and Basket weave (`sinking` true), as weave::strips
fn weave_strips(point: vec2<f32>, width: f32, sinking: bool) -> f32 {
    let cell = point * STRIP_CELLS;
    let corner = floor(cell);
    let inside = cell - corner;
    let half = width * 0.5;
    let in_down = abs(inside.x - 0.5) < half;
    let in_across = abs(inside.y - 0.5) < half;
    if in_down && in_across {
        return 1.0;
    }

    let down_on_top = (weave_rem2(corner.x + corner.y) < 1.0) != sinking;
    if in_down {
        return weave_strip_tone(inside.y, down_on_top, half, width, sinking);
    }

    if in_across {
        return weave_strip_tone(inside.x, !down_on_top, half, width, sinking);
    }

    return 0.0;
}

// One twill stitch `across` cells from its column's middle and `down` cells from its top (weave::twill_stitch)
fn twill_stitch(across: f32, down: f32) -> f32 {
    let along_stitch = down / TWILL_STITCH_LENGTH;
    let from_spine = across - TWILL_SPINE_TILT * (along_stitch - 0.5) - TWILL_SPINE_BEND * (along_stitch - 0.5) * (along_stitch - 0.5);
    let width = select(TWILL_TUBE_WIDTH.x, TWILL_TUBE_WIDTH.y, from_spine >= 0.0);
    let tube_tone = TWILL_TUBE_TONE.x + (TWILL_TUBE_TONE.y - TWILL_TUBE_TONE.x) * clamp(along_stitch, 0.0, 1.0);
    let spread = from_spine / width;
    let tube = exp(-0.5 * spread * spread)
        * tube_tone
        * look_smoothstep(0.0, TWILL_TUBE_RISE, down)
        * (1.0 - look_smoothstep(TWILL_STITCH_LENGTH - TWILL_TUBE_FALL, TWILL_STITCH_LENGTH, down));

    let leaning = from_spine - TWILL_BODY_LEAN * (along_stitch - 0.5);
    let body_share = clamp((down - TWILL_BODY_START) / (TWILL_BODY_END - TWILL_BODY_START), 0.0, 1.0);
    let body = (TWILL_BODY_TONE.x + (TWILL_BODY_TONE.y - TWILL_BODY_TONE.x) * body_share)
        * look_smoothstep(TWILL_BODY_EDGES.x - TWILL_BODY_EDGE_SOFTNESS, TWILL_BODY_EDGES.x + TWILL_BODY_EDGE_SOFTNESS, leaning)
        * (1.0 - look_smoothstep(TWILL_BODY_EDGES.y - TWILL_BODY_EDGE_SOFTNESS, TWILL_BODY_EDGES.y + TWILL_BODY_EDGE_SOFTNESS, leaning))
        * look_smoothstep(TWILL_BODY_START, TWILL_BODY_START + TWILL_BODY_RISE, down)
        * (1.0 - look_smoothstep(TWILL_BODY_END - TWILL_BODY_FALL, TWILL_BODY_END, down));
    return max(tube, body);
}

// Twill weave (weave::twill)
fn weave_twill(point: vec2<f32>) -> f32 {
    let cell = point * TWILL_CELLS;
    let sheared = cell.x - 0.5 * cell.y;
    let nearest = floor(2.0 * (sheared - TWILL_COLUMN_OFFSET) + 0.5);
    var value = 0.0;
    for (var shift = -1.0; shift <= 1.0; shift += 1.0) {
        let column = nearest + shift;
        let across = sheared - (TWILL_COLUMN_OFFSET + 0.5 * column);
        let down = weave_rem2(cell.y - (TWILL_STITCH_START + column));
        value = max(max(value, twill_stitch(across, down)), twill_stitch(across, down + 2.0));
    }

    let offset = cell - TWILL_HOLE;
    let hole = offset - floor(offset + 0.5);
    let scaled = hole / TWILL_HOLE_RADII;
    let reach = dot(scaled, scaled) + TWILL_HOLE_SLANT * hole.x * hole.y;
    return clamp(value * (1.0 - TWILL_HOLE_DEPTH * exp(-0.5 * reach)), 0.0, 1.0);
}

// The weaves (Weave::value)
fn look_weave(layer: Operation, p: vec2<f32>) -> f32 {
    let style = look_word(layer, WEAVE_STYLE);
    var point = p;
    let disorder = look_float(layer, WEAVE_DISORDER);
    if style == WEAVE_TWILL && disorder > 0.0 {
        // Pushed by waves that repeat with the pattern (weave::twill_pushed)
        let seed = layer.ids.z;
        let wave_period = look_lattice_period(look_period(layer), TWILL_DISORDER_WAVES);
        let waves = p * f32(TWILL_DISORDER_WAVES);
        let wave = vec2(tiled_gradient(waves, wave_period, seed ^ TWILL_ACROSS_SALT), tiled_gradient(waves, wave_period, seed ^ TWILL_DOWN_SALT)) * 2.0 - 1.0;
        point = p + wave * (disorder * TWILL_DISORDER_REACH / TWILL_CELLS);
    }

    // A shift of one repeat across or down moves half a repeat along each turned axis
    if look_word(layer, WEAVE_DIAGONAL) != 0u {
        point = vec2(point.x + point.y, point.y - point.x) * 0.5;
    }

    switch style {
        case WEAVE_FABRIC: { return weave_fabric(point); }
        case WEAVE_TWILL: { return weave_twill(point); }
        case WEAVE_STRIPS: { return weave_strips(point, STRIP_WIDTH, false); }
        default: { return weave_strips(point, BASKET_STRIP_WIDTH, true); }
    }
}

// Ridged noise (smooth_noise::ridged_value): layers of tiling gradient noise, each twice as fine as the last, folded into creases where it crosses mid grey
fn ridged_noise(p: vec2<f32>, detail: u32, sharpness: f32, seed: u32, period: u32) -> f32 {
    let power = RIDGE_SOFTEST_POWER - RIDGE_POWER_RANGE * clamp(sharpness, 0.0, 1.0);
    var sum = 0.0;
    var amplitude = 1.0;
    var total = 0.0;
    for (var index = 0u; index < detail; index++) {
        let frequency = 1u << index;
        let periods = vec2(look_lattice_period(period, frequency));
        let noise = tiled_gradient_by_axis(p * f32(frequency), periods, seed + index * LAYER_SEED_STRIDE);
        let fold = clamp(abs(noise - 0.5) * RIDGE_FOLD, 0.0, 1.0);
        sum += amplitude * look_power(fold, power);
        total += amplitude;
        amplitude *= SMOOTH_ROUGHNESS;
    }

    return clamp((sum / total - RIDGE_MIDDLE) * RIDGE_GAIN + 0.5, 0.0, 1.0);
}

// Smooth noise (smooth_noise::value): layers of tiling gradient noise, each twice as fine as the last and squashed down more; or Ridged noise
fn look_noise(layer: Operation, p: vec2<f32>) -> f32 {
    let seed = layer.ids.z;
    let period = look_period(layer);
    let detail = clamp(look_word(layer, NOISE_DETAIL), 1u, SMOOTH_MOST_LAYERS);
    if look_word(layer, NOISE_STYLE) == NOISE_RIDGED {
        return ridged_noise(p, detail, look_float(layer, NOISE_SHARPNESS), seed, period);
    }
    let stretch = clamp(look_word(layer, NOISE_STRETCH), 1u, SMOOTH_MOST_LAYERS);

    var sum = 0.0;
    var amplitude = 1.0;
    var total = 0.0;
    var squash = 1u;
    for (var index = 0u; index < detail; index++) {
        squash = min(squash * stretch, SMOOTH_MOST_SQUASHED);
        let across = 1u << index;
        let down = across * squash;
        let periods = vec2(look_lattice_period(period, across), look_lattice_period(period, down));
        let at = vec2(p.x * f32(across), p.y * f32(down));
        sum += amplitude * (tiled_gradient_by_axis(at, periods, seed + index * LAYER_SEED_STRIDE) - 0.5);
        total += amplitude;
        amplitude *= SMOOTH_ROUGHNESS;
    }

    return clamp(sum / total * SMOOTH_GAIN + 0.5, 0.0, 1.0);
}

// Three 0..1 random values of feature `index` of lattice cell `cell`, brought into `periods` first (0: never), as pattern_look::lattice_feature
fn look_lattice_feature(cell: vec2<i32>, seed: u32, periods: vec2<u32>, index: u32) -> vec3<f32> {
    let x = bitcast<u32>(look_wrap(cell.x, periods.x));
    let y = bitcast<u32>(look_wrap(cell.y, periods.y));
    let hash = pcg3d(vec3(x ^ (seed * FEATURE_SEED_SALT), y, seed * FEATURE_SEED_STRIDE + index * FEATURE_INDEX_STRIDE));
    return vec3<f32>(hash) / 4294967296.0;
}

// One layer of Domed cells: every nearby cell's dome, the highest one drawn (domed_cells::dome)
fn cell_dome(point: vec2<f32>, roundness: f32, variation: f32, seed: u32, period: u32) -> f32 {
    let base = floor(point);
    let cell = vec2<i32>(base);
    let f = point - base;

    // A cone with a rounded tip, sqrt(d² + tip²) - tip
    let tip = DOME_SHARPEST_TIP + (DOME_ROUNDEST_TIP - DOME_SHARPEST_TIP) * roundness * roundness;
    let drop = sqrt(DOME_RADIUS * DOME_RADIUS + tip * tip) - tip;
    var height = 0.0;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let feature = look_lattice_feature(cell + vec2(dx, dy), seed, vec2(period), 0u);
            let offset_x = f32(dx) + 0.5 + (feature.x - 0.5) * DOME_JITTER - f.x;
            let offset_y = f32(dy) + 0.5 + (feature.y - 0.5) * DOME_JITTER - f.y;
            let fall = sqrt(offset_x * offset_x + offset_y * offset_y + tip * tip) - tip;
            height = max(height, max(1.0 - fall / drop, 0.0) * (1.0 - variation * feature.z));
        }
    }

    return height;
}

// Hammered (hammered::value): the deepest of the nine nearby dents, over a slow two-layer wave
fn hammered(p: vec2<f32>, depth: f32, roundness: f32, variation: f32, seed: u32, period: u32) -> f32 {
    let lattice_period = look_lattice_period(period, DENTS);
    let point = p * f32(DENTS);
    let base = floor(point);
    let cell = vec2<i32>(base);
    let f = point - base;

    var deepest = 0.0;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let feature = look_lattice_feature(cell + vec2(dx, dy), seed, vec2(lattice_period), 0u);
            let offset_x = f32(dx) + 0.5 + (feature.x - 0.5) * DENT_JITTER - f.x;
            let offset_y = f32(dy) + 0.5 + (feature.y - 0.5) * DENT_JITTER - f.y;
            let reach = sqrt(offset_x * offset_x + offset_y * offset_y) / (DENT_RADIUS * (DENT_SMALLEST + DENT_SIZE_SPREAD * feature.x));
            let profile = roundness * (1.0 - reach * reach) + (1.0 - roundness) * (1.0 - reach);
            deepest = max(deepest, max(profile, 0.0) * (1.0 - variation * feature.z));
        }
    }

    var wave = 0.0;
    var amplitude = DENT_WAVE_FIRST_WEIGHT;
    var total = 0.0;
    for (var index = 0u; index < DENT_WAVE_LAYERS; index++) {
        let frequency = 1u << index;
        let periods = vec2(look_lattice_period(lattice_period, frequency));
        wave += amplitude * tiled_gradient_by_axis(point * f32(frequency), periods, seed + DENT_WAVE_SALT + index * LAYER_SEED_STRIDE);
        total += amplitude;
        amplitude *= DENT_WAVE_LAYER_WEIGHT;
    }

    return clamp(DENT_SURFACE - DENT_DEEPEST * depth * deepest + DENT_WAVINESS * (wave / total - 0.5), 0.0, 1.0);
}

// Domed cells (domed_cells::value): layers of domes, each twice as fine as the last; or Hammered
fn look_cell_fields(layer: Operation, p: vec2<f32>) -> f32 {
    let seed = layer.ids.z;
    let period = look_period(layer);
    if look_word(layer, CELL_FIELDS_STYLE) == CELL_FIELDS_DENTS {
        let depth = look_float(layer, CELL_FIELDS_DEPTH);
        return hammered(p, depth, look_float(layer, CELL_FIELDS_ROUNDNESS), look_float(layer, CELL_FIELDS_VARIATION), seed, period);
    }
    let detail = clamp(look_word(layer, CELL_FIELDS_DETAIL), 1u, DOME_MOST_LAYERS);
    let roundness = look_float(layer, CELL_FIELDS_ROUNDNESS);
    let variation = look_float(layer, CELL_FIELDS_VARIATION);

    var sum = 0.0;
    var amplitude = 1.0;
    var total = 0.0;
    for (var index = 0u; index < detail; index++) {
        let frequency = 1u << index;
        sum += amplitude * cell_dome(p * f32(frequency), roundness, variation, seed + index * LAYER_SEED_STRIDE, look_lattice_period(period, frequency));
        total += amplitude;
        amplitude *= DOME_LAYER_WEIGHT;
    }

    return clamp(sum / total, 0.0, 1.0);
}

// How far across (in repeats) Fur's flow bends its lattice at `point` (fur::warp)
fn fur_warp(point: vec2<f32>, flow: u32, waviness: f32, seed: u32, period: u32) -> f32 {
    if flow == FUR_FLOW_FLOWING {
        let periods = vec2(look_lattice_period(period, FUR_FLOWING_WAVES.x), look_lattice_period(period, FUR_FLOWING_WAVES.y));
        let at = vec2(point.x * f32(FUR_FLOWING_WAVES.x), point.y * f32(FUR_FLOWING_WAVES.y));
        return waviness * FUR_FLOWING_REACH * (tiled_gradient_by_axis(at, periods, seed ^ FUR_WARP_SALT) - 0.5);
    }

    // Strands fan out from the partings, most at the top of each repeat
    if flow == FUR_FLOW_PARTED {
        let fan = 0.5 - 0.5 * cos(LOOK_TAU * point.y);
        return min(waviness, FUR_MOST_PARTED) * fan * sin(LOOK_TAU * FUR_PARTINGS * point.x) / (LOOK_TAU * FUR_PARTINGS);
    }

    let waves = f32(FUR_STRAIGHT_WAVES);
    let periods = vec2(look_lattice_period(period, FUR_STRAIGHT_WAVES));
    return waviness * FUR_STRAIGHT_REACH * (tiled_gradient_by_axis(vec2(point.x * waves, point.y * waves), periods, seed ^ FUR_WARP_SALT) - 0.5);
}

// Brushed (brushed::Brushed::value): rows with hard edges, each a smooth streak through random tones at knots shifted by the row's own share of a knot
fn brushed(p: vec2<f32>, length: f32, rows_word: u32, vertical: bool, seed: u32, period: u32) -> f32 {
    let point = select(p, vec2(p.y, p.x), vertical);
    let rows = max(rows_word, 1u);
    let knots = u32(clamp(floor(1.0 / max(length, 1.17549435e-38) + 0.5), 1.0, BRUSHED_MOST_KNOTS));
    let periods = vec2(look_lattice_period(period, rows), look_lattice_period(period, knots));

    // Rows centred on whole steps across, so the repeat's edge runs through the middle of a row
    let row = i32(floor(point.y * f32(rows) + 0.5));
    let shift = look_lattice_feature(vec2(row, 0), seed ^ BRUSHED_SHIFT_SALT, periods, 0u).x;
    let at = point.x * f32(knots) + shift;
    let knot = floor(at);
    let along = at - knot;
    let start_tone = look_lattice_feature(vec2(row, i32(knot)), seed, periods, 0u).x;
    let end_tone = look_lattice_feature(vec2(row, i32(knot) + 1), seed, periods, 0u).x;
    return start_tone + (end_tone - start_tone) * along * along * (3.0 - 2.0 * along);
}

// Fur (fur::value): tapered strands rooted in a lattice laid along the flow, each searched in its own and the neighbouring cells; or Brushed
fn look_strands(layer: Operation, point: vec2<f32>) -> f32 {
    let seed = layer.ids.z;
    let period = look_period(layer);
    if look_word(layer, STRANDS_STYLE) == STRANDS_BRUSHED {
        let vertical = look_word(layer, BRUSHED_VERTICAL) != 0u;
        return brushed(point, look_float(layer, BRUSHED_LENGTH), look_word(layer, BRUSHED_ROWS), vertical, seed, period);
    }
    let flow = look_word(layer, FUR_FLOW);
    let waviness = look_float(layer, FUR_WAVINESS);
    let bend = fur_warp(point, flow, waviness, seed, period);

    // Strands keep their width where the bend squeezes or spreads the lattice
    let ahead = fur_warp(vec2(point.x + FUR_SLOPE_STEP, point.y), flow, waviness, seed, period);
    let squeeze = max((point.x + FUR_SLOPE_STEP + ahead - point.x - bend) / FUR_SLOPE_STEP, FUR_NARROWEST);

    let lattice = vec2((point.x + bend) * f32(FUR_CELLS.x), point.y * f32(FUR_CELLS.y));
    let base = floor(lattice);
    let cell = vec2<i32>(base);
    let f = lattice - base;
    let periods = vec2(look_lattice_period(period, FUR_CELLS.x), look_lattice_period(period, FUR_CELLS.y));

    var tone = FUR_FLOOR;
    for (var dy = 0; dy >= -1; dy--) {
        for (var dx = -1; dx <= 1; dx++) {
            let at = cell + vec2(dx, dy);
            for (var strand = 1u; strand <= FUR_STRANDS_PER_CELL; strand++) {
                let feature = look_lattice_feature(at, seed, periods, strand);
                let lean = (look_lattice_feature(at, seed ^ FUR_SLANT_SALT, periods, strand).x - 0.5) * FUR_SLANT;
                let along = (f.y - f32(dy) - feature.y) / (FUR_LENGTH * (FUR_SHORTEST + FUR_LENGTH_SPREAD * feature.z));
                if along < 0.0 || along > 1.0 {
                    continue;
                }

                let from_strand = (f32(dx) + feature.x - f.x) + (lean * along + (feature.z - 0.5) * FUR_CURL * along * along);
                let half_width = FUR_HALF_WIDTH * squeeze * (1.0 - FUR_TAPER * along);
                let profile = clamp(1.0 - abs(from_strand) / half_width, 0.0, 1.0) * (0.5 + 0.5 * feature.z) * FUR_BRIGHTNESS;
                tone = max(tone, profile * look_power(max(sin(along * LOOK_PI), 0.0), FUR_FADE_POWER));
            }
        }
    }

    return clamp(tone, 0.0, 1.0);
}

// `octaves` noise layers from `frequency` cells per repeat on (`squash` times as many down), each twice as fine and `roughness` as strong as the last, around mid grey (moss::layers)
fn moss_layers(p: vec2<f32>, period: u32, seed: u32, octaves: u32, frequency: u32, roughness: f32, squash: u32) -> f32 {
    var sum = 0.0;
    var amplitude = 1.0;
    var total = 0.0;
    for (var octave = 0u; octave < octaves; octave++) {
        let across = frequency << octave;
        let down = across * squash;
        let periods = vec2(look_lattice_period(period, across), look_lattice_period(period, down));
        sum += amplitude * (tiled_gradient_by_axis(vec2(p.x * f32(across), p.y * f32(down)), periods, seed + octave * LAYER_SEED_STRIDE) - 0.5);
        total += amplitude;
        amplitude *= roughness;
    }

    return sum / total + 0.5;
}

// Fine grain (moss::grain)
fn moss_grain(p: vec2<f32>, period: u32, seed: u32, frequency: u32, octaves: u32) -> f32 {
    let shifted = p + vec2(FINE_GRAIN_SHIFT / f32(frequency));
    return moss_layers(shifted, period, seed + FINE_GRAIN_SALT, octaves, frequency, FINE_GRAIN_ROUGHNESS, 1u);
}

// The brightest of the nine nearby cells' blobs (moss::blobs), each `jitter` off its cell's middle: a clump's dome lit from above, or with `pore` a pore's bowl
fn moss_blobs(p: vec2<f32>, frequency: u32, jitter: f32, period: u32, seed: u32, density: f32, sizes: vec3<f32>, ragged: f32, pore: bool) -> f32 {
    let at = p * f32(frequency);
    let base = floor(at);
    let cell = vec2<i32>(base);
    let f = at - base;
    let lattice_period = look_lattice_period(period, frequency);

    var brightest = 0.0;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let feature = look_lattice_feature(cell + vec2(dx, dy), seed, vec2(lattice_period), 0u);
            if fract(feature.z * BLOB_PRESENCE_SPREAD) >= density {
                continue;
            }

            let offset_x = f32(dx) + 0.5 + (feature.x - 0.5) * jitter - f.x;
            let offset_y = f32(dy) + 0.5 + (feature.y - 0.5) * jitter - f.y;
            let radius = sizes.x + (sizes.y - sizes.x) * look_power(fract(feature.z * BLOB_SIZE_SPREAD), sizes.z);
            let reach = sqrt(offset_x * offset_x + offset_y * offset_y) / radius + ragged;
            let tone = fract(feature.z * BLOB_TONE_SPREAD);
            let t = clamp(reach, 0.0, 1.0);
            var value: f32;
            if pore {
                let bowl = 1.0 - t * t;
                value = bowl * bowl * (SHALLOWEST_PORE + (1.0 - SHALLOWEST_PORE) * tone);
            } else {
                let top = clamp(UNDERSIDE + (1.0 - UNDERSIDE) * offset_y / radius, 0.0, 1.0);
                value = sqrt(1.0 - t * t) * top * (CLUMP_DARKEST + (1.0 - CLUMP_DARKEST) * tone);
            }
            brightest = max(brightest, value);
        }
    }

    return brightest;
}

// Moss (moss::moss): domed clumps at three sizes with torn edges, gathered into masses, with grain, flecks and holes
fn moss(p: vec2<f32>, coverage: f32, clump_size: f32, grain: f32, seed: u32, period: u32) -> f32 {
    let field = moss_layers(p, period, seed + MASS_SALT, MASS_LAYERS, MASS_CELLS, MASS_ROUGHNESS, MASS_SQUASH);
    let mass = clamp((field - 0.5) * MASS_HARDNESS + (coverage - 0.5) * MASS_COVERAGE_REACH + 0.5, 0.0, 1.0);
    let tear = (moss_layers(p, period, seed + TEAR_SALT, TEAR_LAYERS, TEAR_CELLS, TEAR_ROUGHNESS, 1u) - 0.5) * TEAR;

    var clumps = 0.0;
    for (var index = 0u; index < 3u; index++) {
        let sizes = vec3(CLUMP_SMALLEST[index] * clump_size, CLUMP_LARGEST[index] * clump_size, CLUMP_SKEW);
        let lit = moss_blobs(p, CLUMP_CELLS[index], CLUMP_JITTER, period, seed + CLUMP_SALT * index, CLUMP_DENSITIES[index], sizes, tear, false);
        clumps = max(clumps, lit * (1.0 - CLUMP_LAYER_DIMMING * f32(index)));
    }

    let fine = moss_grain(p, period, seed + MOSS_GRAIN_SALT, MOSS_GRAIN_CELLS, MOSS_GRAIN_LAYERS);
    let speck = clamp((moss_grain(p, period, seed + SPECK_SALT, SPECK_CELLS, SPECK_LAYERS) - SPECK_FROM) * SPECK_HARDNESS, 0.0, 1.0) * grain;
    let holes = clamp((HOLE_BELOW - moss_grain(p, period, seed + HOLE_SALT, HOLE_CELLS, HOLE_LAYERS)) * HOLE_HARDNESS, 0.0, 1.0);
    let grained = 1.0 + (fine - 0.5) * MOSS_GRAIN * grain;
    let lit = (CLUMP_FLOOR + CLUMP_LIGHT * clumps * clumps) * mass * grained * (1.0 - HOLE_DEPTH * holes);
    return clamp(MOSS_GROUND + MOSS_GROUND_GRAIN * fine * fine + lit + speck * SPECK_TONE * (SPECK_BARE + mass), 0.0, 1.0);
}

// The gap between the distances to the nearest two points of a jittered lattice at `point` (in cells), and the nearest point's tone (skin_pores::nearest_two)
fn crease_nearest_two(point: vec2<f32>, period: u32, seed: u32) -> vec2<f32> {
    let base = floor(point);
    let cell = vec2<i32>(base);
    let f = point - base;
    var first = LOOK_UNREACHED;
    var second = LOOK_UNREACHED;
    var tone = 0.0;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let feature = look_lattice_feature(cell + vec2(dx, dy), seed, vec2(period), 0u);
            let offset_x = f32(dx) + 0.5 + (feature.x - 0.5) * CREASE_JITTER - f.x;
            let offset_y = f32(dy) + 0.5 + (feature.y - 0.5) * CREASE_JITTER - f.y;
            let squared = offset_x * offset_x + offset_y * offset_y;
            if squared < first {
                second = first;
                first = squared;
                tone = feature.z;
            } else {
                second = min(second, squared);
            }
        }
    }

    return vec2(sqrt(max(second, 0.0)) - sqrt(max(first, 0.0)), tone);
}

// `p` bent by the slow wave and the quick wobble, where the crease networks are read (skin_pores::crease_point)
fn crease_point(p: vec2<f32>, seed: u32, period: u32) -> vec2<f32> {
    let bend_across = moss_layers(p, period, seed + CREASE_WARP_ACROSS_SALT, CREASE_WARP_LAYERS, CREASE_WARP_CELLS, CREASE_WARP_ROUGHNESS, 1u) - 0.5;
    let bend_down = moss_layers(p, period, seed + CREASE_WARP_DOWN_SALT, CREASE_WARP_LAYERS, CREASE_WARP_CELLS, CREASE_WARP_ROUGHNESS, 1u) - 0.5;
    let wobble_across = moss_layers(p, period, seed + CREASE_WOBBLE_ACROSS_SALT, 1u, CREASE_WOBBLE_CELLS, 1.0, 1u) - 0.5;
    let wobble_down = moss_layers(p, period, seed + CREASE_WOBBLE_DOWN_SALT, 1u, CREASE_WOBBLE_CELLS, 1.0, 1u) - 0.5;
    return p + vec2(bend_across, bend_down) * CREASE_WARP + vec2(wobble_across, wobble_down) * CREASE_WOBBLE;
}

// Skin pores (skin_pores::skin_pores): grainy mottled skin crossed by three bent networks of broken creases, with pores along the middle network's creases
fn skin_pores(p: vec2<f32>, pores: f32, pore_size: f32, creases: f32, seed: u32, period: u32) -> f32 {
    let warped = crease_point(p, seed, period);

    var crease = 0.0;
    var near_crease = 0.0;
    var shade = 0.0;
    for (var index = 0u; index < 3u; index++) {
        let cells = CREASE_CELLS[index];
        let nearest = crease_nearest_two(warped * f32(cells), look_lattice_period(period, cells), seed + index * LAYER_SEED_STRIDE);
        let edge = clamp(nearest.x / CREASE_WIDTH, 0.0, 1.0);
        crease += CREASE_DEPTHS[index] * (1.0 - edge) * (1.0 - edge);
        if index == PORE_NETWORK {
            near_crease = clamp(1.0 - nearest.x / PORE_CREASE_REACH, 0.0, 1.0);
        }
        if index == SHADE_NETWORK {
            shade = (nearest.y - 0.5) * clamp(nearest.x / CELL_SHADE_FADE, 0.0, 1.0);
        }
    }

    let fine = moss_grain(p, period, seed + SKIN_GRAIN_SALT, SKIN_GRAIN_CELLS, SKIN_GRAIN_LAYERS);
    let unbroken = moss_layers(p, period, seed + CREASE_BREAK_SALT, 1u, CREASE_BREAK_CELLS, 1.0, 1u);
    let mottling = moss_layers(p, period, seed + MOTTLING_SALT, MOTTLING_LAYERS, 1u, MOTTLING_ROUGHNESS, 1u);
    crease = min(crease, DEEPEST_CREASES) * clamp((unbroken - CREASE_BREAK_BELOW) * CREASE_BREAK_HARDNESS, 0.0, 1.0)
        * (CREASE_GRAIN_FLOOR + CREASE_GRAIN_REACH * fine);

    let sizes = vec3(PORE_SMALLEST * pore_size, PORE_LARGEST * pore_size, PORE_SKEW);
    // Only a point near a crease can hold a pore, so the rest skips the search
    var pits = 0.0;
    if near_crease > 0.0 {
        pits = moss_blobs(p, PORE_CELLS, PORE_JITTER, period, seed + PORES_SALT, pores, sizes, 0.0, true) * near_crease;
    }

    let height = SKIN_MIDDLE + SKIN_MOTTLING * (mottling - 0.5) + SKIN_GRAIN * (fine - 0.5) - SKIN_CREASE_DEPTH * creases * crease - SKIN_PORE_DEPTH * pits
        + CELL_SHADE * shade;
    return clamp(height, 0.0, 1.0);
}

// Moss or Skin pores
fn look_moss(layer: Operation, p: vec2<f32>) -> f32 {
    let seed = layer.ids.z;
    let period = look_period(layer);
    let first = look_float(layer, MOSS_FIRST);
    let second = look_float(layer, MOSS_SECOND);
    let third = look_float(layer, MOSS_THIRD);
    if look_word(layer, MOSS_STYLE) == MOSS_SKIN_PORES {
        return skin_pores(p, first, second, third, seed, period);
    }
    return moss(p, first, second, third, seed, period);
}

// 1 where `edge` is above 0, else 0 (tile_looks::step)
fn geo_step(edge: f32) -> f32 {
    return select(0.0, 1.0, edge > 0.0);
}

// 0 below `at`, 1 above it, or an S-curve `width` wide centred on it when that's a ramp wide enough (tile_looks::soft_step)
fn geo_soft_step(at: f32, width: f32) -> f32 {
    if width >= GEO_NARROWEST_RAMP {
        let t = clamp((at + width * 0.5) / width, 0.0, 1.0);
        return t * t * (3.0 - 2.0 * t);
    }

    return geo_step(at);
}

// 0 at `edge` and below, rising to 1 across `width` when it's a ramp wide enough, else a sharp step (tile_looks::ramp_up)
fn geo_ramp_up(edge: f32, width: f32) -> f32 {
    if width >= GEO_NARROWEST_RAMP {
        return clamp(edge / width, 0.0, 1.0);
    }

    return geo_step(edge);
}

// The shape cell of a Digital camo layer holding block `block`: `cells` shape cells in `blocks` blocks when repeating (`blocks` > 0), else cells `size` blocks wide (digital_camo::Axis::cell)
fn camo_cell(block: i32, blocks: i32, cells: i32, size: i32) -> i32 {
    if blocks > 0 {
        return camo_floor_div(block * cells, blocks);
    }
    return camo_floor_div(block, size);
}

// The first block of shape cell `cell` (digital_camo::Axis::start)
fn camo_start(cell: i32, blocks: i32, cells: i32, size: i32) -> i32 {
    if blocks > 0 {
        return camo_floor_div(cell * blocks + cells - 1, cells);
    }
    return cell * size;
}

// `a` / `b` rounded down, for `b` > 0
fn camo_floor_div(a: i32, b: i32) -> i32 {
    let quotient = a / b;
    if a % b != 0 && a < 0 {
        return quotient - 1;
    }
    return quotient;
}

// `count` × `size` rounded to a whole number, at least 1 (digital_camo::whole)
fn camo_whole(count: f32, size: f32) -> i32 {
    return max(i32(round(count * size)), 1);
}

// Digital camo (digital_camo::digital_camo)
fn geo_digital_camo(p: vec2<f32>, blocks: u32, shape: u32, shares: vec2<f32>, layers: u32, seed: u32, period: u32) -> f32 {
    let per_repeat = i32(max(blocks, 1u));
    let repeat = i32(period) * per_repeat;
    var block = vec2<i32>(floor(p * f32(per_repeat)));
    if repeat > 0 {
        block = vec2(look_wrap(block.x, u32(repeat)), look_wrap(block.y, u32(repeat)));
    }

    var tone = CAMO_GROUND;
    for (var index = 0u; index < min(layers, 4u); index++) {
        let size = camo_whole(f32(shape), CAMO_LAYER_SIZES[index]);
        var cells = 0;
        if repeat > 0 {
            cells = max(i32(round(f32(repeat) / f32(size))), 1);
        }
        let widest = camo_whole(f32(size), 2.0);
        let narrowest = size;
        let tallest = size;
        let shortest = camo_whole(f32(size), 0.5);
        let layer_seed = seed + index * CAMO_LAYER_SEED_STRIDE;
        let home = vec2(camo_cell(block.x, repeat, cells, size), camo_cell(block.y, repeat, cells, size));

        // A rectangle reaches at most two shape cells right and one down
        for (var dy = -1; dy <= 0; dy++) {
            for (var dx = -2; dx <= 0; dx++) {
                let cell = home + vec2(dx, dy);
                var wrapped = cell;
                if repeat > 0 {
                    wrapped = vec2(look_wrap(cell.x, u32(cells)), look_wrap(cell.y, u32(cells)));
                }
                let hash = pcg3d(vec3(bitcast<u32>(wrapped.x) ^ (layer_seed * CAMO_HASH_SEED_SALT), bitcast<u32>(wrapped.y), layer_seed * CAMO_HASH_SEED_STRIDE));
                let start = vec2(camo_start(cell.x, repeat, cells, size), camo_start(cell.y, repeat, cells, size));
                let cell_size = vec2(camo_start(cell.x + 1, repeat, cells, size), camo_start(cell.y + 1, repeat, cells, size)) - start;
                let left = i32(hash.x % u32(max(cell_size.x, 1)));
                let top = i32(hash.y % u32(max(cell_size.y, 1)));
                let width = min(narrowest + i32((hash.x >> CAMO_SIZE_BITS) % u32(widest - narrowest + 1)), camo_start(cell.x + 3, repeat, cells, size) - start.x - left);
                let height = min(shortest + i32((hash.y >> CAMO_SIZE_BITS) % u32(tallest - shortest + 1)), camo_start(cell.y + 2, repeat, cells, size) - start.y - top);

                let inside = block - start - vec2(left, top);
                if inside.x >= 0 && inside.x < width && inside.y >= 0 && inside.y < height && (hash.z & 255u) < CAMO_LAYER_DRAWN[index] {
                    let chance = f32(hash.z) / 4294967296.0;
                    if chance < shares.x {
                        tone = CAMO_DARK;
                    } else if chance < shares.x + shares.y {
                        tone = CAMO_LIGHT;
                    } else {
                        tone = CAMO_GROUND;
                    }
                }
            }
        }
    }
    return tone;
}

// Tiles (tile_looks::tiles)
fn geo_tiles(p: vec2<f32>, size: f32, softness: f32, variation: f32, seed: u32, period: u32) -> f32 {
    let cell = floor(p);
    let f = p - cell;
    let half = size * 0.5;
    let tile = geo_soft_step(half - abs(f.x - 0.5), softness) * geo_soft_step(half - abs(f.y - 0.5), softness);
    if variation <= 0.0 {
        return tile;
    }

    let tone = look_lattice_feature(vec2<i32>(cell), seed, vec2(period), 0u).x;
    return tile * (1.0 - variation * tone);
}

// Bricks (tile_looks::bricks)
fn geo_bricks(p: vec2<f32>, mortar: f32, offset: f32, bevel: f32, variation: f32, seed: u32, period: u32) -> f32 {
    let row = floor(p.y * 2.0);
    let fy = p.y * 2.0 - row;
    let iy = i32(row);
    let shift = select(0.0, offset, ((iy % 2) + 2) % 2 == 1);
    let x = p.x + shift;
    let column = floor(x);
    let fx = x - column;
    let edge = min(min(fx, 1.0 - fx), min(fy, 1.0 - fy) * 0.5) - mortar * 0.5;
    let brick = geo_ramp_up(edge, bevel);
    if variation <= 0.0 {
        return brick;
    }

    let tone = look_lattice_feature(vec2(i32(column), iy), seed, vec2(period, look_lattice_period(period, 2u)), 0u).x;
    return brick * (1.0 - variation * tone);
}

// Where the vertical joint on column line `i` of row `j` lies (in cells), and its random value (tile_looks::vertical_joint)
fn geo_vertical_joint(i: i32, j: i32, seed: u32, periods: vec2<u32>) -> vec2<f32> {
    let first_row = j - ((i + j + 1) & 1);
    let value = look_lattice_feature(vec2(i, first_row), seed, periods, VERTICAL_JOINT).x;
    return vec2(f32(i) + JOINT_REACH * (value * 2.0 - 1.0), value);
}

// Where the horizontal joint on row line `j` of column `i` lies (in cells), and its random value (tile_looks::horizontal_joint)
fn geo_horizontal_joint(i: i32, j: i32, seed: u32, periods: vec2<u32>) -> vec2<f32> {
    let first_column = i - ((i + j) & 1);
    let value = look_lattice_feature(vec2(first_column, j), seed, periods, HORIZONTAL_JOINT).x;
    return vec2(f32(j) + JOINT_REACH * (value * 2.0 - 1.0), value);
}

// Random tiles (tile_looks::random_tiles, tile_looks::base_tile)
fn geo_random_tiles(p: vec2<f32>, splits: u32, gap: f32, bevel: f32, variation: f32, seed: u32, period: u32) -> f32 {
    let periods = vec2(look_lattice_period(period, RANDOM_TILE_CELLS));
    let at = p * f32(RANDOM_TILE_CELLS);
    let base = floor(at);
    let whole = vec2<i32>(base);
    let f = at - base;
    let first_i = whole.x - select(0, 1, f.x < 0.5);
    let first_j = whole.y - select(0, 1, f.y < 0.5);

    // The base tile: every grid corner is a T, every joint two cells long and moved off its line at random
    var cell = whole;
    var left = base.x;
    var right = base.x + 1.0;
    var top = base.y;
    var bottom = base.y + 1.0;
    var stretched = false;
    for (var dj = 0; dj < 2; dj++) {
        for (var di = 0; di < 2; di++) {
            let i = first_i + di;
            let j = first_j + dj;
            let near_x = geo_vertical_joint(i, j, seed, periods);
            let far_x = geo_vertical_joint(i + 1, j, seed, periods);
            let near_y = geo_horizontal_joint(i, j, seed, periods);
            let far_y = geo_horizontal_joint(i, j + 1, seed, periods);
            if at.x >= near_x.x && at.x < far_x.x && at.y >= near_y.x && at.y < far_y.x {
                cell = vec2(i, j);
                left = near_x.x;
                right = far_x.x;
                top = near_y.x;
                bottom = far_y.x;
                stretched = far_x.y > near_x.y || far_y.y > near_y.y;
            }
        }
    }

    // Walk down the cuts to the piece holding the point, numbering pieces as a binary tree
    var node = 1u;
    let cut_seed = seed + CUT_SALT;
    for (var depth = 0u; depth < min(splits, 4u); depth++) {
        let cut = look_lattice_feature(cell, cut_seed, periods, node + SPLIT_LEVEL_STRIDE * (depth + 1u));
        let width = right - left;
        let height = bottom - top;
        var across = cut.y < 0.5;
        if width > height * LONGER_SIDE {
            across = true;
        } else if height > width * LONGER_SIDE {
            across = false;
        }
        let t = CUT_FROM + CUT_SPREAD * cut.z;
        let cut_x = left + width * t;
        let cut_y = top + height * t;
        let before_x = at.x < cut_x;
        let before_y = at.y < cut_y;
        if cut.x < SPLIT_CHANCES[depth] && (depth > 0u || stretched) {
            if across {
                if before_x { right = cut_x; } else { left = cut_x; }
            } else if before_y {
                bottom = cut_y;
            } else {
                top = cut_y;
            }
            node = node * 2u + select(u32(before_y), u32(before_x), across);
        } else {
            node = node * 2u;
        }
    }

    let edge = min(min(at.x - left, right - at.x), min(at.y - top, bottom - at.y)) - gap * 0.5;
    let tile = geo_ramp_up(edge, bevel);
    if variation <= 0.0 {
        return tile;
    }

    let tone = look_lattice_feature(cell, seed + TILE_TONE_SALT, periods, node + TILE_TONE_INDEX).x;
    return tile * (1.0 - variation * tone);
}

// Hexagons (tile_looks::hexagons)
fn geo_hexagons(p: vec2<f32>, outline: f32, gap: f32, fill: f32, variation: f32, seed: u32, period: u32) -> f32 {
    var rows = 0u;
    var y = p.y;
    if period > 0u {
        rows = max(u32(round(f32(period) / GEO_SQRT_3)) * 2u, 2u);
        y = p.y * (f32(rows) / f32(period)) * GEO_HEXAGON_ROW;
    }
    let x = p.x;

    // Two lattices of centres, the second shifted half a hexagon across and one row down: the nearer centre is this hexagon's
    let pair_height = 2.0 * GEO_HEXAGON_ROW;
    let a = vec2(floor(x + 0.5), floor(y / pair_height + 0.5));
    let b = vec2(floor(x) + 0.5, floor(y / pair_height) + 0.5);
    let to_a = vec2(x - a.x, y - a.y * pair_height);
    let to_b = vec2(x - b.x, y - b.y * pair_height);
    let on_b = to_b.x * to_b.x + to_b.y * to_b.y < to_a.x * to_a.x + to_a.y * to_a.y;
    let d = select(to_a, to_b, on_b);

    // Distance to the three pairs of edges, and how far along the nearest edge the point lies
    let across = vec3(d.x, d.x * 0.5 + d.y * GEO_HEXAGON_ROW, d.x * 0.5 - d.y * GEO_HEXAGON_ROW);
    let along = vec3(d.y, -d.x * GEO_HEXAGON_ROW + d.y * 0.5, d.x * GEO_HEXAGON_ROW + d.y * 0.5);
    var nearest = abs(across.x);
    var position = along.x;
    if abs(across.y) > nearest {
        nearest = abs(across.y);
        position = along.y;
    }
    if abs(across.z) > nearest {
        nearest = abs(across.z);
        position = along.z;
    }

    let half_edge = 0.5 / GEO_SQRT_3;
    let on_bar = 0.5 - nearest - outline * 0.5 < 0.0 && abs(position) - (half_edge - gap) < 0.0;
    if on_bar && outline > 0.0 {
        return 1.0;
    }

    let shade = clamp(1.0 - nearest / 0.5, 0.0, 1.0) * fill;
    if variation <= 0.0 {
        return shade;
    }

    let centre = select(vec2(a.x, a.y * 2.0), vec2(b.x, b.y * 2.0), on_b);
    let cell = vec2(i32(round(centre.x * 2.0)), i32(round(centre.y)));
    let tone = look_lattice_feature(cell, seed, vec2(look_lattice_period(period, 2u), rows), 0u).x;
    return shade * (1.0 - variation * tone);
}

// Tread plate (tile_looks::tread_plate)
fn geo_tread_plate(p: vec2<f32>, bars: u32, length: f32, width: f32, base: f32, grain: f32, seed: u32, period: u32) -> f32 {
    let scaled = p * TREAD_CELLS;
    let cell = floor(scaled);
    let f = scaled - cell;
    let u = f.x - 0.5;
    let v = f.y - 0.5;
    let turned = (((i32(cell.x) + i32(cell.y)) % 2) + 2) % 2 == 1;
    let half_root = 0.70710677;
    let along = select(u + v, u - v, turned) * half_root;
    let across = select(v - u, u + v, turned) * half_root;

    let spacing = BAR_SPACING * width;
    let middle = (f32(bars) - 1.0) * 0.5;
    var height = 0.0;
    for (var bar = 0u; bar < min(bars, 5u); bar++) {
        let bar_offset = (f32(bar) - middle) * spacing;
        var reach = max(length, SHORTEST_BAR);
        if bars > 1u {
            reach = min(reach, BAR_REACH - abs(bar_offset) - BAR_MARGIN);
        }

        // An outer bar with no room left in its cell is left out, not drawn inside out
        if reach <= 0.0 {
            continue;
        }

        let a = along / reach;
        let b = (across - bar_offset) / width;
        let dome = clamp(1.0 - (a * a + b * b), 0.0, 1.0);
        height = max(height, sqrt(dome));
    }

    var plate = base + (1.0 - base) * height;
    if grain > 0.0 {
        let fine = f32(PLATE_GRAIN_CELLS);
        let mottling = tiled_gradient(p * fine, look_lattice_period(period, PLATE_GRAIN_CELLS), seed) - 0.5;
        plate += grain * mottling * (1.0 - height);
    }
    return clamp(plate, 0.0, 1.0);
}

// How far into its repeat `x` lies (line_looks::fraction)
fn geo_fraction(x: f32) -> f32 {
    return x - floor(x);
}

// Checker (line_looks::checker)
fn geo_checker(p: vec2<f32>, variation: f32, dark: f32, seed: u32, period: u32) -> f32 {
    let cell = vec2<i32>(floor(p * 2.0));
    if ((cell.x + cell.y) % 2 + 2) % 2 != 0 {
        return dark;
    }

    if variation <= 0.0 {
        return 1.0;
    }

    let grey = look_lattice_feature(cell, seed, vec2(look_lattice_period(period, 2u)), 0u).x;
    return 1.0 + (grey - 1.0) * variation;
}

// Stripes (line_looks::stripes)
fn geo_stripes(p: vec2<f32>, width: f32, softness: f32, slant: i32) -> f32 {
    let along = geo_fraction(p.x + f32(slant) * p.y);
    let half = width * 0.5;
    let inside = half - abs(geo_fraction(along - half + 0.5) - 0.5);
    return geo_soft_step(inside, softness);
}

// The tone of Halftone dots' dot at lattice position `dot` (line_looks::dot_tone)
fn geo_dot_tone(dot: vec2<f32>, dots: u32, tone: u32, seed: u32, period: u32) -> f32 {
    let count = f32(dots);
    let down = (dot.y - floor(dot.y / count) * count) / count + 0.5 / count;
    if tone == HALFTONE_RAMP {
        return down;
    }
    if tone == HALFTONE_MIRRORED {
        return abs(down * 2.0 - 1.0);
    }

    var sum = 0.0;
    var amplitude = 1.0;
    var total = 0.0;
    for (var layer = 0u; layer < CLOUDY_LAYERS; layer++) {
        let cycles = CLOUDY_CYCLES << layer;
        let per_dot = f32(cycles) / count;
        let periods = vec2(look_lattice_period(period, cycles));
        sum += amplitude * (tiled_gradient_by_axis(dot * per_dot, periods, seed + layer * CLOUDY_SEED_STRIDE) - 0.5);
        total += amplitude;
        amplitude *= 0.5;
    }
    return clamp(sum / total * CLOUDY_GAIN + 0.5, 0.0, 1.0);
}

// Halftone dots (line_looks::halftone_dots)
fn geo_halftone_dots(p: vec2<f32>, dots: u32, size: f32, tone: u32, seed: u32, period: u32) -> f32 {
    let scaled = p * f32(dots);
    let base = floor(scaled);
    let f = scaled - base;
    let cell = vec2<i32>(base);
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let dot = vec2<f32>(cell + vec2(dx, dy));
            let radius = SMALLEST_DOT + (size - SMALLEST_DOT) * geo_dot_tone(dot, dots, tone, seed, period);
            let o = f - vec2(f32(dx), f32(dy)) - 0.5;
            if o.x * o.x + o.y * o.y - radius * radius < 0.0 {
                return 1.0;
            }
        }
    }
    return 0.0;
}

// 0 up to `at`, rising to 1 across `width` (line_looks::ramp)
fn geo_ramp(x: f32, at: f32, width: f32) -> f32 {
    return clamp((x - at) / width, 0.0, 1.0);
}

// Wave scales (line_looks::wave_scales)
fn geo_wave_scales(p: vec2<f32>, rings: u32, line: f32, outline: f32, shade: f32) -> f32 {
    let row = i32(floor(p.y / SCALE_ROW));
    for (var offset = SCALE_ROWS_REACHING; offset >= -SCALE_ROWS_REACHING; offset--) {
        let scale_row = row + offset;
        let shift = select(0.0, 0.5, (scale_row % 2 + 2) % 2 == 1);
        let dy = p.y - f32(scale_row) * SCALE_ROW;
        let dx = p.x - (floor(p.x - shift + 0.5) + shift);
        let reach = sqrt(dx * dx + dy * dy) / SCALE_RADIUS;
        if reach - 1.0 > 0.0 {
            continue;
        }

        let count = f32(rings);
        let ring = reach * count;
        let to_line = abs(ring - floor(ring + 0.5)) / count;
        let lines = geo_ramp(to_line, line * 0.5 / count - SCALE_EDGE * 0.5, SCALE_EDGE);
        var rim = 1.0;
        if outline > 0.0 {
            rim = geo_ramp(1.0 - reach, outline - SCALE_EDGE * 0.5, SCALE_EDGE);
        }
        let light = SCALE_LIGHT * (1.0 - shade * reach * reach);
        return SCALE_DARK + (light - SCALE_DARK) * lines * rim;
    }
    return 0.0;
}

// Gradient (line_looks::gradient)
fn geo_gradient(p: vec2<f32>, direction: u32, mirror: bool, curve: f32) -> f32 {
    let vertical = direction == RAMP_UP || direction == RAMP_DOWN;
    let along = geo_fraction(select(p.x, p.y, vertical));
    var ramp = along;
    if mirror {
        ramp = 1.0 - abs(along * 2.0 - 1.0);
    } else if direction == RAMP_UP || direction == RAMP_LEFT {
        ramp = 1.0 - along;
    }
    return select(0.0, pow(ramp, curve), ramp > 0.0);
}

// Round gradient (line_looks::round_gradient)
fn geo_round_gradient(p: vec2<f32>, around: bool, centre: vec2<f32>, angle: f32, radius: f32) -> f32 {
    let offset = vec2(geo_fraction(p.x), geo_fraction(p.y)) - centre;
    if around {
        return geo_fraction(atan2(offset.y, offset.x) / LOOK_TAU - angle / 360.0);
    }

    let reach = length(offset) / radius;
    return select(0.0, reach, reach - 1.0 < 0.0);
}

// Tiles, Bricks, Random tiles, Hexagons, Tread plate, Checker, Stripes, Halftone dots, Wave scales, Gradient or Round gradient
fn look_geo(layer: Operation, p: vec2<f32>) -> f32 {
    let seed = layer.ids.z;
    let period = look_period(layer);
    let first = look_float(layer, GEO_FIRST);
    let second = look_float(layer, GEO_FIRST + 1u);
    let third = look_float(layer, GEO_FIRST + 2u);
    let fourth = look_float(layer, GEO_FIRST + 3u);
    switch look_word(layer, GEO_STYLE) {
        case GEO_TILES: { return geo_tiles(p, first, second, third, seed, period); }
        case GEO_BRICKS: { return geo_bricks(p, first, second, third, fourth, seed, period); }
        case GEO_RANDOM_TILES: { return geo_random_tiles(p, look_word(layer, GEO_FIRST), second, third, fourth, seed, period); }
        case GEO_HEXAGONS: { return geo_hexagons(p, first, second, third, fourth, seed, period); }
        case GEO_TREAD_PLATE: {
            let grain = look_float(layer, GEO_FIRST + 4u);
            return geo_tread_plate(p, look_word(layer, GEO_FIRST), second, third, fourth, grain, seed, period);
        }
        case GEO_CHECKER: { return geo_checker(p, first, second, seed, period); }
        case GEO_STRIPES: { return geo_stripes(p, first, second, bitcast<i32>(look_word(layer, GEO_FIRST + 2u))); }
        case GEO_HALFTONE_DOTS: { return geo_halftone_dots(p, look_word(layer, GEO_FIRST), second, look_word(layer, GEO_FIRST + 2u), seed, period); }
        case GEO_WAVE_SCALES: { return geo_wave_scales(p, look_word(layer, GEO_FIRST), second, third, fourth); }
        case GEO_GRADIENT: { return geo_gradient(p, look_word(layer, GEO_FIRST), look_word(layer, GEO_FIRST + 1u) != 0u, third); }
        case GEO_ROUND_GRADIENT: {
            let radius = look_float(layer, GEO_FIRST + 4u);
            return geo_round_gradient(p, look_word(layer, GEO_FIRST) != 0u, vec2(second, third), fourth, radius);
        }
        case GEO_DIGITAL_CAMO: {
            let layers = look_word(layer, GEO_FIRST + 4u);
            return geo_digital_camo(p, look_word(layer, GEO_FIRST), look_word(layer, GEO_FIRST + 1u), vec2(third, fourth), layers, seed, period);
        }
        default: { return 0.0; }
    }
}

// Gradient noise centred on 0 at (`across`, `along`) with `cells` lattice cells per repeat each way (planks::grain's wave)
fn grain_wave(across: f32, along: f32, cells: vec2<u32>, salt: u32, seed: u32, period: u32) -> f32 {
    let periods = vec2(look_lattice_period(period, cells.x), look_lattice_period(period, cells.y));
    return tiled_gradient_by_axis(vec2(across * f32(cells.x), along * f32(cells.y)), periods, seed + salt) - 0.5;
}

// The weighted sum of three grain waves (the `waves` of planks::grain)
fn grain_waves(across: f32, along: f32, cells: array<vec2<u32>, 3>, weights: vec3<f32>, salts: vec3<u32>, seed: u32, period: u32) -> f32 {
    var sum = 0.0;
    for (var index = 0u; index < 3u; index++) {
        sum += weights[index] * grain_wave(across, along, cells[index], salts[index], seed, period);
    }
    return sum;
}

// 0 at `at`, rising to 1 across `width` (planks::ramp)
fn grain_ramp(value: f32, at: f32, width: f32) -> f32 {
    return clamp((value - at) / width, 0.0, 1.0);
}

// The wood surface at (`across`, `along`) the grain (planks::grain)
fn planks_grain(across: f32, along: f32, rings: f32, base_seed: u32, period: u32) -> f32 {
    let seed = base_seed + GRAIN_SALT;
    let bend = grain_waves(across, along, GRAIN_BEND_CELLS, GRAIN_BEND_WEIGHTS, GRAIN_BEND_SALTS, seed, period);
    let rise = across * rings + bend * RING_BEND * rings;
    let phase = rise - floor(rise);
    let ring = phase * phase * phase;

    let fibres = grain_waves(across, along, GRAIN_FIBRE_CELLS, GRAIN_FIBRE_WEIGHTS, GRAIN_FIBRE_SALTS, seed, period);
    let fibre = clamp(0.5 + GRAIN_FIBRE_CONTRAST * GRAIN_FIBRES * fibres, 0.0, GRAIN_FIBRE_BRIGHTEST);
    let pores = grain_ramp(grain_wave(across, along, GRAIN_PORE_CELLS, GRAIN_PORE_SALT, seed, period), GRAIN_PORE_FROM, GRAIN_PORE_RAMP);
    let patches = grain_waves(across, along, GRAIN_PATCH_CELLS, GRAIN_PATCH_WEIGHTS, GRAIN_PATCH_SALTS, seed, period) + GRAIN_PATCH_FIBRES * fibres;
    let light = grain_ramp(patches, GRAIN_LIGHT_PATCH_FROM, GRAIN_LIGHT_PATCH_RAMP);
    let dark = 1.0 - grain_ramp(patches, GRAIN_DARK_PATCH_FROM, GRAIN_DARK_PATCH_RAMP);
    let grit = GRAIN_GRIT_FLOOR + GRAIN_GRIT_STRENGTH * grain_wave(across, along, GRAIN_GRIT_CELLS, GRAIN_GRIT_SALT, seed, period);

    let surface = GRAIN_UNDERTONE * (GRAIN_UNDERTONE_FLOOR + GRAIN_UNDERTONE_FIBRE * fibre) + GRAIN_RING_TONE * ring * (GRAIN_RING_FLOOR + GRAIN_RING_FIBRE * fibre)
        + GRAIN_PATCHES * light * GRAIN_LIGHT_PATCH_FIBRE * fibre;
    return clamp(surface * grit * (1.0 - GRAIN_PORE_DEPTH * pores) * (1.0 - GRAIN_DARK_PATCH_DEPTH * GRAIN_PATCHES * dark), 0.0, 1.0);
}

// A board's brightness from its grain and tone, or the joint's (planks::board_tone)
fn board_tone(joint: bool, wood: f32, tone: f32, variation: f32) -> f32 {
    if joint {
        return JOINT_TONE;
    }

    let shade = 1.0 + (tone - 0.5) * BOARD_TONE_SPREAD * variation;
    return clamp((DARKEST_WOOD + WOOD_RANGE * wood) * shade, 0.0, 1.0);
}

// One end joint of Strip flooring's slot `slot` in row `row`, in board lengths from the slot's start
fn strip_joint(slot: i32, row: i32, seed: u32, periods: vec2<u32>) -> f32 {
    return (look_lattice_feature(vec2(slot, row), seed ^ JOINT_SALT, periods, 0u).x - 0.5) * JOINT_JITTER;
}

// Strip flooring (planks::strip_flooring)
fn planks_strips(p: vec2<f32>, rows: u32, boards: u32, gap: f32, variation: f32, seed: u32, period: u32) -> f32 {
    let row_float = floor(p.y * f32(rows));
    let row = i32(row_float);
    let across = p.y * f32(rows) - row_float;
    let row_period = look_lattice_period(period, rows);
    let stagger = look_lattice_feature(vec2(row, 0), seed ^ STAGGER_SALT, vec2(row_period, 0u), 0u).x;

    let periods = vec2(look_lattice_period(period, boards), row_period);
    let along_row = p.x * f32(boards) + stagger;
    let slot_float = floor(along_row);
    let slot = i32(slot_float);
    let into = along_row - slot_float;
    var board = slot;
    if into - strip_joint(slot, row, seed, periods) < 0.0 {
        board = slot - 1;
    } else if into - 1.0 - strip_joint(slot + 1, row, seed, periods) >= 0.0 {
        board = slot + 1;
    }
    let start = strip_joint(board, row, seed, periods);
    let length = 1.0 + strip_joint(board + 1, row, seed, periods) - start;
    let along = along_row - f32(board) - start;

    let feature = look_lattice_feature(vec2(board, row), seed ^ BOARD_SALT, periods, 0u);
    let wood = planks_grain(p.y + feature.x * GRAIN_SHIFT.x, p.x + feature.y * GRAIN_SHIFT.y, STRIP_RINGS, seed, period);

    let half_gap = gap * 0.5;
    let half_end_gap = gap * f32(boards) / f32(rows) * 0.5;
    let joint = across - half_gap < 0.0 || 1.0 - across - half_gap < 0.0 || along - half_end_gap < 0.0 || length - along - half_end_gap < 0.0;
    return board_tone(joint, wood, feature.z, variation);
}

// Herringbone (planks::herringbone)
fn planks_herringbone(p: vec2<f32>, zigzags: u32, plank_length: u32, gap: f32, variation: f32, seed: u32, period: u32) -> f32 {
    let length = max(plank_length, 1u);
    let cycle = i32(length * 2u);
    let planks = length * 2u * max(zigzags, 1u);
    let scaled = p * f32(planks);
    let i = i32(floor(scaled.x));
    let j = i32(floor(scaled.y));
    let diagonal = i - j;
    // div_euclid and rem_euclid for a positive cycle
    let remainder = ((diagonal % cycle) + cycle) % cycle;
    let step = (diagonal - remainder) / cycle;
    let horizontal = remainder < i32(length);
    var along = scaled.y - f32(i - cycle * step - cycle + 1);
    var across = scaled.x - f32(i);
    var key = look_wrap(i, look_lattice_period(period, planks)) + VERTICAL_PLANKS;
    var grain_point = p;
    if horizontal {
        along = scaled.x - f32(j + cycle * step);
        across = scaled.y - f32(j);
        key = look_wrap(j, look_lattice_period(period, planks));
        grain_point = p.yx;
    }

    let feature = look_lattice_feature(vec2(key, step), seed ^ PLANK_SALT, vec2(0u, look_lattice_period(period, max(zigzags, 1u))), 0u);
    let wood = planks_grain(grain_point.x + feature.x * GRAIN_SHIFT.x, grain_point.y + feature.y * GRAIN_SHIFT.y, HERRINGBONE_RINGS, seed, period);

    let half_gap = gap * 0.5;
    let joint = across - half_gap < 0.0 || 1.0 - across - half_gap < 0.0 || along - half_gap < 0.0 || f32(length) - along - half_gap < 0.0;
    return board_tone(joint, wood, feature.z, variation);
}

// Strip flooring or Herringbone
fn look_planks(layer: Operation, p: vec2<f32>) -> f32 {
    let seed = layer.ids.z;
    let period = look_period(layer);
    let first = look_word(layer, PLANKS_FIRST);
    let second = look_word(layer, PLANKS_FIRST + 1u);
    let gap = look_float(layer, PLANKS_FIRST + 2u);
    let variation = look_float(layer, PLANKS_FIRST + 3u);
    switch look_word(layer, PLANKS_STYLE) {
        case PLANKS_STRIPS: { return planks_strips(p, first, second, gap, variation, seed, period); }
        case PLANKS_HERRINGBONE: { return planks_herringbone(p, first, second, gap, variation, seed, period); }
        default: { return 0.0; }
    }
}

// A print's tone with woven threads shading it (prints::shaded)
fn prints_shaded(p: vec2<f32>, light: bool, threads: f32, count: f32) -> f32 {
    let print = select(0.0, 1.0, light);
    if threads <= 0.0 {
        return print;
    }

    let cell = floor(p * count);
    let inside = p * count - cell;
    let sum = i32(cell.x) + i32(cell.y);
    let warp = ((sum % 4) + 4) % 4 < 2;
    let over = select(inside.y, inside.x, warp);
    let along = select(inside.x, inside.y, warp);
    let rise = sin(over * LOOK_PI);
    let crown = select(0.0, pow(rise, THREAD_CROWN_POWER), rise > 0.0) * (THREAD_END + THREAD_SWELL * sin(along * LOOK_PI));
    let thread = THREAD_GAP + (1.0 - THREAD_GAP) * crown;
    let woven = (SHADED_DARK + SHADED_RANGE * print) * thread;
    return print + (woven - print) * threads;
}

// Goose-eye twill (prints::goose_eye)
fn prints_goose_eye(p: vec2<f32>, bands: u32, width: f32, threads: f32) -> f32 {
    let f = p - floor(p);
    let across = abs(f.x - 0.5);
    let fold = min(f.y, 1.0 - f.y);
    let b = (across - fold + BAND_PHASE) * f32(bands);
    let band = b - floor(b);
    let edge = across < GOOSE_EYE_LINE || across > 0.5 - GOOSE_EYE_LINE;
    return prints_shaded(p, band < width || edge, threads, GOOSE_EYE_THREADS);
}

// Diamond brocade (prints::diamond_brocade)
fn prints_brocade(p: vec2<f32>, width: f32, length: f32, split: f32, threads: f32) -> f32 {
    let f = p - floor(p);
    let u = f.x - 0.5;
    let v = f.y - 0.5;
    let rising = abs(u + v);
    let falling = abs(u - v);
    let arms = (falling < width && rising < length) || (rising < width && falling < length);
    let arm_line = arms && min(rising, falling) < split;
    let cu = select(f.x - 1.0, f.x, f.x < 0.5);
    let cv = select(f.y - 1.0, f.y, f.y < 0.5);
    let corner = abs(cu) + abs(cv) < CORNER_DIAMOND;
    let corner_line = corner && min(abs(cu + cv), abs(cu - cv)) < split;
    let edge = abs(u) + abs(cv) < EDGE_DIAMOND || abs(cu) + abs(v) < EDGE_DIAMOND;
    let dark = (arms && !arm_line) || (corner && !corner_line) || edge;
    return prints_shaded(p, !dark, threads, BROCADE_THREADS);
}

// Houndstooth (prints::houndstooth)
fn prints_houndstooth(p: vec2<f32>, teeth: u32, threads: f32) -> f32 {
    let f = p - floor(p);
    let right = f.x >= 0.5;
    let low = f.y >= 0.5;
    let b = (f.x + f.y) * 2.0 * f32(teeth);
    let banded = b - floor(b) >= 0.5;
    var dark = select(banded, !banded, right);
    if low != right {
        dark = low;
    }
    return prints_shaded(p, !dark, threads, HOUNDSTOOTH_THREADS);
}

// The rows of cells per Chevron motif (prints::chevron_rows)
fn prints_chevron_rows(columns: u32, dash: u32) -> u32 {
    let step = 2u * dash;
    return step * max((2u * columns + dash) / step, 1u);
}

// Chevron (prints::chevron)
fn prints_chevron(p: vec2<f32>, columns: u32, dash: u32, threads: f32) -> f32 {
    let wide = 2u * columns;
    let tall = prints_chevron_rows(columns, dash);
    let column = i32(floor(p.x * f32(wide)));
    let row = i32(floor(p.y * f32(tall)));
    let c = i32(columns);
    let d = i32(dash);
    let column_in_motif = ((column % (2 * c)) + 2 * c) % (2 * c);
    let step = select(column_in_motif - c + d, c - 1 - column_in_motif, column_in_motif < c);
    let dark = (((row - step) % (2 * d)) + 2 * d) % (2 * d) < d;
    return prints_shaded(p, !dark, threads, f32(wide * CHEVRON_THREADS * 2u));
}

fn look_prints(layer: Operation, p: vec2<f32>) -> f32 {
    let q = p + MOTIF_SHIFT;
    let first = look_word(layer, PRINTS_FIRST);
    let second = look_word(layer, PRINTS_FIRST + 1u);
    let third = look_float(layer, PRINTS_FIRST + 2u);
    let fourth = look_float(layer, PRINTS_FIRST + 3u);
    switch look_word(layer, PRINTS_STYLE) {
        case PRINTS_GOOSE_EYE: { return prints_goose_eye(q, first, bitcast<f32>(second), third); }
        case PRINTS_BROCADE: { return prints_brocade(q, bitcast<f32>(first), bitcast<f32>(second), third, fourth); }
        case PRINTS_HOUNDSTOOTH: { return prints_houndstooth(q, first, bitcast<f32>(second)); }
        case PRINTS_CHEVRON: { return prints_chevron(q, first, second, third); }
        default: { return 0.0; }
    }
}

// Gradient noise at `position` repeating every `cells` times `period` lattice cells each way (knit::knit's noise)
fn knit_noise(position: vec2<f32>, cells: vec2<u32>, salt: u32, seed: u32, period: u32) -> f32 {
    return tiled_gradient_by_axis(position, vec2(look_lattice_period(period, cells.x), look_lattice_period(period, cells.y)), seed + salt);
}

// A thin bright line where noise `value` crosses its middle (knit::ridge)
fn knit_ridge(value: f32, thinness: f32) -> f32 {
    let closeness = 1.0 - abs(value * 2.0 - 1.0);
    return clamp((closeness - thinness) / (1.0 - thinness), 0.0, 1.0);
}

// Whole bend noise cells per repeat for cells `size` lattice units wide, 0 when the look never repeats (knit::bend)
fn knit_bend_cells(period: u32, size: u32) -> u32 {
    if period == 0u {
        return 0u;
    }

    return max((min(period, 0x3fffffffu) * 2u + size) / (2u * size), 1u);
}

// How far the stitch lattice is bent at `p` (knit::bend)
fn knit_bend(p: vec2<f32>, wander: f32, seed: u32, period: u32) -> vec2<f32> {
    if wander == 0.0 {
        return vec2(0.0);
    }

    let cells = vec2(knit_bend_cells(period, KNIT_WANDER_CELL.x), knit_bend_cells(period, KNIT_WANDER_CELL.y));
    var frequency = 1.0 / vec2<f32>(KNIT_WANDER_CELL);
    if period != 0u {
        frequency = vec2<f32>(cells) / f32(period);
    }
    let at = p * frequency;
    let across = tiled_gradient_by_axis(at, cells, seed + KNIT_WANDER_SALTS.x) - 0.5;
    let finer = tiled_gradient_by_axis(at * 2.0, vec2(look_lattice_period(cells.x, 2u), look_lattice_period(cells.y, 2u)), seed + KNIT_WANDER_SALTS.y) - 0.5;
    let down = tiled_gradient_by_axis(at, cells, seed + KNIT_WANDER_SALTS.z) - 0.5;
    return vec2(wander * KNIT_WANDER_ACROSS * (across + KNIT_WANDER_FINER_WEIGHT * finer), wander * KNIT_WANDER_DOWN * down);
}

// Knit stitches at `p` (in stitch columns) (knit::knit)
fn look_knit(layer: Operation, p: vec2<f32>) -> f32 {
    let seed = layer.ids.z;
    let period = look_period(layer);
    let fuzz = look_float(layer, KNIT_FUZZ);
    let slant = look_float(layer, KNIT_SLANT);
    let wander = look_float(layer, KNIT_WANDER);
    let stitches = p + knit_bend(p, wander, seed, period);

    let column_float = floor(stitches.x);
    let column = i32(column_float);
    let x = stitches.x - column_float;
    let left = 0.5 - x > 0.0;
    let inward = select(1.0 - x, x, left) * 2.0;
    let rows = stitches.y * KNIT_ROWS_PER_COLUMN - inward * slant + select(0.5, 0.0, left);
    let leg_float = floor(rows);
    let leg = i32(leg_float);
    let off_middle = rows - leg_float - 0.5;

    let half_column = column * 2 + select(1, 0, left);
    let periods = vec2(look_lattice_period(period, 2u), look_lattice_period(period, u32(KNIT_ROWS_PER_COLUMN)));
    let stitch = look_lattice_feature(vec2(half_column, leg), seed, periods, 0u);
    let thickness = KNIT_LEG_THICKNESS * (1.0 + wander * KNIT_WANDER_THICKNESS * (stitch.y - 0.5));
    let across = KNIT_LEG_EDGE + KNIT_LEG_RISE * sqrt(clamp(1.0 - (off_middle * thickness) * (off_middle * thickness), 0.0, 1.0));
    let along = pow(sin(clamp(inward * KNIT_LEG_REACH + KNIT_LEG_START, 0.0, 1.0) * LOOK_PI), KNIT_LEG_SHARPNESS);
    let ply = 1.0 - KNIT_TWIST * (0.5 + 0.5 * cos(LOOK_TAU * (inward * KNIT_TWIST_ALONG + off_middle * KNIT_TWIST_ACROSS)));
    let height = across * along * ply * (KNIT_STITCH_TONE_BASE + KNIT_STITCH_TONE_SPREAD * stitch.x) * (1.0 + wander * KNIT_WANDER_TONE * (stitch.z - 0.5));

    let fibre_cells = vec2(KNIT_LEG_FIBRE_CELLS.x, KNIT_LEG_FIBRE_CELLS.y * u32(KNIT_ROWS_PER_COLUMN));
    let leg_fibres = knit_noise(vec2(stitches.x * f32(KNIT_LEG_FIBRE_CELLS.x), rows * f32(KNIT_LEG_FIBRE_CELLS.y)), fibre_cells, KNIT_LEG_FIBRE_SALT, seed, period);
    let streak = knit_ridge(leg_fibres, KNIT_LEG_FIBRE_THINNESS) * across;
    let hair = knit_ridge(knit_noise(p * f32(KNIT_HAIR_CELLS), vec2(KNIT_HAIR_CELLS), KNIT_HAIR_SALT, seed, period), KNIT_HAIR_THINNESS);
    let shows = knit_noise(p * f32(KNIT_HAIR_MASK_CELLS), vec2(KNIT_HAIR_MASK_CELLS), KNIT_HAIR_MASK_SALT, seed, period);
    let fibre = max(KNIT_LEG_FIBRE * streak, hair * clamp((shows - KNIT_HAIR_SHOWS_FROM) * KNIT_HAIR_FADE, 0.0, 1.0));
    let fluff = knit_noise(p * f32(KNIT_FLUFF_CELLS), vec2(KNIT_FLUFF_CELLS), KNIT_FLUFF_SALT, seed, period);

    let value = KNIT_TONE + KNIT_CONTRAST * (height - KNIT_MIDDLE_HEIGHT) * (1.0 - KNIT_FUZZ_FLATTENS * fuzz)
        + fuzz * (KNIT_FIBRE_BRIGHTNESS * fibre + KNIT_FLUFF * (fluff - 0.5));
    return clamp(value, 0.0, 1.0);
}

// `p` pushed around by `amount` of two slow noise waves (camouflage::warp)
fn camouflage_warp(p: vec2<f32>, period: u32, seed: u32, amount: f32, frequency: u32, octaves: u32) -> vec2<f32> {
    let across = moss_layers(p, period, seed + CAMO_WARP_ACROSS_SALT, octaves, frequency, CAMO_WARP_ROUGHNESS, 1u) - 0.5;
    let down = moss_layers(p, period, seed + CAMO_WARP_DOWN_SALT, octaves, frequency, CAMO_WARP_ROUGHNESS, 1u) - 0.5;
    return p + vec2(across, down) * amount;
}

// `p` moved into the first `period` repeats (camouflage::within_one_period); a point already inside stays as it is
fn camouflage_within_period(p: vec2<f32>, period: u32) -> vec2<f32> {
    if period == 0u {
        return p;
    }
    let span = f32(period);
    let wrapped = p - floor(p / span) * span;
    return select(wrapped, p, p >= vec2(0.0) & p < vec2(span));
}

// Woodland camouflage (camouflage::camouflage): three warped blob fields, each cut hard into its tone over the base
fn look_camouflage(layer: Operation, point: vec2<f32>) -> f32 {
    let seed = layer.ids.z;
    let period = look_period(layer);
    let coverage = look_float(layer, CAMOUFLAGE_COVERAGE);
    let p = camouflage_within_period(point, period);
    let bent = camouflage_warp(p, period, seed, look_float(layer, CAMOUFLAGE_WOBBLE), CAMO_WARP_CELLS, CAMO_WARP_LAYERS);
    var tone = CAMO_TONES[0];
    for (var index = 0u; index < 3u; index++) {
        let field = moss_layers(bent, period, seed + CAMO_FIELD_SALT * (index + 1u), CAMO_LAYERS, 1u, CAMO_ROUGHNESS, 1u);
        let cut = 0.5 + CAMO_CUT_SPREAD * (CAMO_CUT_OFFSETS[index] + CAMO_COVERAGE_REACH * (0.5 - coverage));
        if field - cut > 0.0 {
            tone = CAMO_TONES[index + 1u];
        }
    }
    return tone;
}

// The value of the look at `p` (in repeats) of its plane
fn look_pattern(layer: Operation, p: vec2<f32>) -> f32 {
    // So far out a float can't tell one cell from the next (or isn't a number): every look draws it flat
    if look_is_nan(p.x) || look_is_nan(p.y) || max(abs(p.x), abs(p.y)) > LOOK_FARTHEST {
        return 0.0;
    }

    switch layer.ids.y {
        case LOOK_CLOUDS: { return look_clouds(layer, p); }
        case LOOK_CELLS: { return look_cells(layer, p); }
        case LOOK_CRUMPLED_FOIL: { return look_crumpled_foil(layer, p); }
        case LOOK_WEAVE: { return look_weave(layer, p); }
        case LOOK_NOISE: { return look_noise(layer, p); }
        case LOOK_CELL_FIELDS: { return look_cell_fields(layer, p); }
        case LOOK_STRANDS: { return look_strands(layer, p); }
        case LOOK_MOSS: { return look_moss(layer, p); }
        case LOOK_GEO: { return look_geo(layer, p); }
        case LOOK_PLANKS: { return look_planks(layer, p); }
        case LOOK_PRINTS: { return look_prints(layer, p); }
        case LOOK_KNIT: { return look_knit(layer, p); }
        case LOOK_CAMOUFLAGE: { return look_camouflage(layer, p); }
        default: { return 0.0; }
    }
}
