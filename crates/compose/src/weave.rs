//! Woven looks that tile: Fabric weave (blocks of rounded threads), Twill weave (rope-like columns of slanted stitches), Strip weave (flat strips over and under) and Basket weave (wide strips that sink where they pass under)

use texturecraft_geom::glam::Vec2;
use texturecraft_texel::noise;

use crate::organic::smoothstep;

/// Which woven look to draw
pub(crate) enum Weave {
    /// Blocks of rounded threads, alternately down and across
    Fabric,
    /// Columns of slanted stitches, pushed around by `disorder` (0 to 1)
    Twill { disorder: f32 },
    /// Flat strips over and under each other, shadowed where they pass under
    Strips,
    /// Wide strips, bright where they cross over and sinking into the dark where they pass under
    Basket,
}

/// Fabric weave: blocks per repeat side, threads per block, a thread's half width as a share of its pitch and its tapered ends as a share of the block
const FABRIC_BLOCKS: f32 = 2.0;
const FABRIC_THREADS: f32 = 5.0;
const FABRIC_THREAD_HALF_WIDTH: f32 = 0.42;
const FABRIC_THREAD_END: f32 = 0.11;

/// Strip and Basket weave: cells per repeat side (one crossing each), and each strip's width as a share of its cell
const STRIP_CELLS: f32 = 2.0;
// 0.389 and 0.749, not 0.39 and 0.75: a strip edge at a round share of a cell can fall exactly on a sample point, which rounding puts on either side in different repeats
const STRIP_WIDTH: f32 = 0.389;
const BASKET_STRIP_WIDTH: f32 = 0.749;

/// Strip weave: how far (in cells) a strip darkens before passing under another, and how dark it gets there
const STRIP_SHADOW_LENGTH: f32 = 0.0625;
const STRIP_SHADOW_DEPTH: f32 = 0.24;

/// Twill weave: stitch cells per repeat side
const TWILL_CELLS: f32 = 16.0;

/// Twill columns run along the shear u − v/2, half a cell apart: column 0's middle across, and where its stitch starts down (cells)
const TWILL_COLUMN_OFFSET: f32 = 0.6135;
const TWILL_STITCH_START: f32 = 1.1163;

/// A twill stitch's length down its column (cells; it overlaps the next by a little), and its spine's tilt and bend across (cells, by s − ½ and (s − ½)², s 0 to 1 down it)
const TWILL_STITCH_LENGTH: f32 = 2.3844;
const TWILL_SPINE_TILT: f32 = 0.0641;
const TWILL_SPINE_BEND: f32 = -0.6906;

/// Its bright tube: widths left and right of the spine (standard deviations, cells), tone from top to bottom, and how far it fades in at the top and out at the bottom (cells)
const TWILL_TUBE_WIDTH: [f32; 2] = [0.145, 0.0837];
const TWILL_TUBE_TONE: [f32; 2] = [1.2572, 0.5812];
const TWILL_TUBE_RISE: f32 = 0.9834;
const TWILL_TUBE_FALL: f32 = 0.6121;

/// Its grey body beside the tube: tone from top to bottom, left and right edges from the spine with their softness, how it leans against the spine, and where it starts, rises, ends and falls down the stitch (cells)
const TWILL_BODY_TONE: [f32; 2] = [0.9918, 0.3891];
const TWILL_BODY_EDGES: [f32; 2] = [-0.3398, -0.2331];
const TWILL_BODY_EDGE_SOFTNESS: f32 = 0.3;
const TWILL_BODY_LEAN: f32 = -0.3;
const TWILL_BODY_START: f32 = 0.4699;
const TWILL_BODY_RISE: f32 = 0.7659;
const TWILL_BODY_END: f32 = 2.1075;
const TWILL_BODY_FALL: f32 = 0.3198;

/// The dark hole in each cell where four stitches meet: its middle, radii across and down (cells), its slant and its depth
const TWILL_HOLE: Vec2 = Vec2::new(0.2857, 0.5195);
const TWILL_HOLE_RADII: Vec2 = Vec2::new(0.107, 0.2006);
const TWILL_HOLE_SLANT: f32 = -1.0714;
const TWILL_HOLE_DEPTH: f32 = 0.6828;

/// How far (in stitch cells) Disorder 1 pushes the twill, and the push's waves per repeat
const TWILL_DISORDER_REACH: f32 = 3.0;
const TWILL_DISORDER_WAVES: u32 = 4;
const TWILL_ACROSS_SALT: u32 = 0x1F83_D9AB;
const TWILL_DOWN_SALT: u32 = 0x5BE0_CD19;

impl Weave {
    /// The look at `point` (in repeats), turned 45° (and so √2 larger, to keep whole repeats) when `diagonal`, meeting itself every `period` repeats when given
    pub(crate) fn value(&self, point: Vec2, diagonal: bool, seed: u32, period: Option<u32>) -> f32 {
        let point = match self {
            Weave::Twill { disorder } if *disorder > 0.0 => twill_pushed(point, *disorder, seed, period),
            _ => point,
        };

        // A shift of one repeat across or down moves half a repeat along each turned axis: every look here repeats then too
        let point = if diagonal { Vec2::new(point.x + point.y, point.y - point.x) * 0.5 } else { point };
        match self {
            Weave::Fabric => fabric(point),
            Weave::Twill { .. } => twill(point),
            Weave::Strips => strips(point, STRIP_WIDTH, false),
            Weave::Basket => strips(point, BASKET_STRIP_WIDTH, true),
        }
    }
}

/// Fabric weave: rounded threads with a curved top, filling each block, down in one and across in the next
fn fabric(point: Vec2) -> f32 {
    let block = point * FABRIC_BLOCKS;
    let (column, row) = (block.x.floor(), block.y.floor());
    let inside = block - Vec2::new(column, row);
    let down = (column + row).rem_euclid(2.0) < 1.0;
    let (across, along) = if down { (inside.x, inside.y) } else { (inside.y, inside.x) };

    let from_middle = ((across * FABRIC_THREADS).fract() - 0.5) / FABRIC_THREAD_HALF_WIDTH;
    let profile = (1.0 - from_middle * from_middle).max(0.0);
    let end = (along.min(1.0 - along) / FABRIC_THREAD_END).clamp(0.0, 1.0);
    profile * (1.0 - (1.0 - end) * (1.0 - end))
}

/// Strip weave (`sinking` false) and Basket weave (`sinking` true): one strip down and one across per cell, crossing in its middle, alternately over and under
fn strips(point: Vec2, width: f32, sinking: bool) -> f32 {
    let cell = point * STRIP_CELLS;
    let (column, row) = (cell.x.floor(), cell.y.floor());
    let inside = cell - Vec2::new(column, row);
    let half = width * 0.5;
    let (in_down, in_across) = ((inside.x - 0.5).abs() < half, (inside.y - 0.5).abs() < half);
    if in_down && in_across {
        return 1.0;
    }

    // Which strip crosses over in this cell; the two looks are drawn with opposite ones on top
    let down_on_top = ((column + row).rem_euclid(2.0) < 1.0) != sinking;

    // Past the crossing band (in cells), a strip is in the gap that leads to this cell's crossing
    let tone = |along: f32, on_top: bool| {
        let past = (along - 0.5).abs() - half;
        if sinking {
            // Highest over its crossing, down to the gap's middle at half way, and lowest where it passes under
            let toward = (past / (1.0 - width)).clamp(0.0, 1.0);
            if on_top { 1.0 - toward } else { toward }
        } else if on_top {
            1.0
        } else {
            1.0 - STRIP_SHADOW_DEPTH * (1.0 - past / STRIP_SHADOW_LENGTH).clamp(0.0, 1.0)
        }
    };

    if in_down {
        tone(inside.y, down_on_top)
    } else if in_across {
        tone(inside.x, !down_on_top)
    } else {
        0.0
    }
}

/// Twill weave: columns of long slanted stitches, each a bright rounded tube beside a grey body, each column a cell along from the next, with a dark hole where four stitches meet
fn twill(point: Vec2) -> f32 {
    let cell = point * TWILL_CELLS;
    let sheared = cell.x - 0.5 * cell.y;
    let nearest = (2.0 * (sheared - TWILL_COLUMN_OFFSET) + 0.5).floor();

    // The nearest column and its neighbours, each with its stitch here and the one before (whose tail reaches past two cells)
    let mut value: f32 = 0.0;
    for column in [nearest - 1.0, nearest, nearest + 1.0] {
        let across = sheared - (TWILL_COLUMN_OFFSET + 0.5 * column);
        let down = cell.y - (TWILL_STITCH_START + column);
        let down = down.rem_euclid(2.0);
        value = value.max(twill_stitch(across, down)).max(twill_stitch(across, down + 2.0));
    }

    let hole = cell - TWILL_HOLE;
    let hole = hole - (hole + 0.5).floor();
    let reach = (hole / TWILL_HOLE_RADII).length_squared() + TWILL_HOLE_SLANT * hole.x * hole.y;
    (value * (1.0 - TWILL_HOLE_DEPTH * (-0.5 * reach).exp())).clamp(0.0, 1.0)
}

/// One twill stitch `across` cells from its column's middle and `down` cells from its top
fn twill_stitch(across: f32, down: f32) -> f32 {
    let along_stitch = down / TWILL_STITCH_LENGTH;
    let from_spine = across - TWILL_SPINE_TILT * (along_stitch - 0.5) - TWILL_SPINE_BEND * (along_stitch - 0.5) * (along_stitch - 0.5);
    let width = TWILL_TUBE_WIDTH[usize::from(from_spine >= 0.0)];
    let tube_tone = TWILL_TUBE_TONE[0] + (TWILL_TUBE_TONE[1] - TWILL_TUBE_TONE[0]) * along_stitch.clamp(0.0, 1.0);
    let tube = (-0.5 * (from_spine / width).powi(2)).exp()
        * tube_tone
        * smoothstep(0.0, TWILL_TUBE_RISE, down)
        * (1.0 - smoothstep(TWILL_STITCH_LENGTH - TWILL_TUBE_FALL, TWILL_STITCH_LENGTH, down));

    let leaning = from_spine - TWILL_BODY_LEAN * (along_stitch - 0.5);
    let body_share = ((down - TWILL_BODY_START) / (TWILL_BODY_END - TWILL_BODY_START)).clamp(0.0, 1.0);
    let [left, right] = TWILL_BODY_EDGES;
    let body = (TWILL_BODY_TONE[0] + (TWILL_BODY_TONE[1] - TWILL_BODY_TONE[0]) * body_share)
        * smoothstep(left - TWILL_BODY_EDGE_SOFTNESS, left + TWILL_BODY_EDGE_SOFTNESS, leaning)
        * (1.0 - smoothstep(right - TWILL_BODY_EDGE_SOFTNESS, right + TWILL_BODY_EDGE_SOFTNESS, leaning))
        * smoothstep(TWILL_BODY_START, TWILL_BODY_START + TWILL_BODY_RISE, down)
        * (1.0 - smoothstep(TWILL_BODY_END - TWILL_BODY_FALL, TWILL_BODY_END, down));
    tube.max(body)
}

/// `point` pushed up to `disorder` × [`TWILL_DISORDER_REACH`] stitch cells by waves that repeat with the pattern
fn twill_pushed(point: Vec2, disorder: f32, seed: u32, period: Option<u32>) -> Vec2 {
    let wave_period = period.map(|repeats| repeats.saturating_mul(TWILL_DISORDER_WAVES));
    let waves = point * TWILL_DISORDER_WAVES as f32;
    let wave = |salt: u32| noise::tiled_gradient(waves.to_array(), wave_period, seed ^ salt) * 2.0 - 1.0;
    let reach = disorder * TWILL_DISORDER_REACH / TWILL_CELLS;
    point + Vec2::new(wave(TWILL_ACROSS_SALT), wave(TWILL_DOWN_SALT)) * reach
}
