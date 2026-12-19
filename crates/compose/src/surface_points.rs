//! Per-layout table of covered texels with their 3D world positions and surface area weights

use rayon::prelude::*;
use texturecraft_geom::NO_TRI;

use crate::eval::Inputs;

/// Rows processed per parallel band when collecting covered texels
const BUILD_BAND_ROWS: u32 = 32;

/// Triangles with 3D area at or below this get the fallback per-texel weight
const MIN_TRIANGLE_AREA: f32 = 1e-12;

/// Positive fallback area weight so degenerate triangles never divide by zero
const MIN_TEXEL_AREA: f32 = 1e-12;

type BandPoints = (Vec<u32>, Vec<[f32; 3]>, Vec<f32>, f64);

/// Covered texels of one texture set layout in 3D world space
pub(crate) struct SurfacePoints {
    /// Flat atlas index (`y * width + x`) of each covered texel
    pub(crate) texels: Vec<u32>,
    /// 3D position relative to the mesh bounds minimum corner at each covered texel center
    pub(crate) positions: Vec<[f32; 3]>,
    /// Approximate 3D surface area per covered texel (triangle 3D area / triangle covered texel count)
    pub(crate) areas: Vec<f32>,
    /// Mean world-space spacing between adjacent covered texels (`sqrt(total_area / count)`)
    pub(crate) texel_spacing: f32,
}

impl SurfacePoints {
    /// Build from the mesh and UV G-buffer of `inputs`
    pub(crate) fn build(inputs: &Inputs) -> SurfacePoints {
        let gbuf = inputs.gbuf;
        let mesh = inputs.mesh;
        let (width, height) = (gbuf.width, gbuf.height);

        // Subtract the bounds minimum before interpolating so meshes far from the origin keep f32 precision
        let origin = inputs.bounds.0;
        if width == 0 || height == 0 {
            return SurfacePoints { texels: Vec::new(), positions: Vec::new(), areas: Vec::new(), texel_spacing: 0.0 };
        }

        // Count covered texels per triangle so mixed-resolution UDIM tiles weight by 3D surface area
        let triangle_count = mesh.indices.len() / 3;
        let mut triangle_texels = vec![0u32; triangle_count];
        for &triangle in &gbuf.tri {
            if triangle != NO_TRI
                && let Some(count) = triangle_texels.get_mut(triangle as usize)
            {
                *count = count.saturating_add(1);
            }
        }

        let triangle_areas: Vec<f32> = triangle_texels
            .into_par_iter()
            .enumerate()
            .map(|(triangle, count)| {
                if count == 0 {
                    return MIN_TEXEL_AREA;
                }

                let Some([a, b, c]) = mesh.tri(triangle) else { return MIN_TEXEL_AREA };
                let (Some(&pa), Some(&pb), Some(&pc)) = (mesh.positions.get(a), mesh.positions.get(b), mesh.positions.get(c)) else {
                    return MIN_TEXEL_AREA;
                };
                let area = 0.5 * (pb - pa).cross(pc - pa).length();
                if area.is_finite() && area > MIN_TRIANGLE_AREA { (area / count as f32).max(MIN_TEXEL_AREA) } else { MIN_TEXEL_AREA }
            })
            .collect();

        // Gather covered texels band by band in parallel, then flatten in atlas order
        let band_count = height.div_ceil(BUILD_BAND_ROWS);
        let bands: Vec<BandPoints> = (0..band_count)
            .into_par_iter()
            .map(|band| {
                let first_row = band * BUILD_BAND_ROWS;
                let last_row = (first_row + BUILD_BAND_ROWS).min(height);
                let mut texels = Vec::new();
                let mut positions = Vec::new();
                let mut areas = Vec::new();
                let mut area_sum = 0.0f64;
                for y in first_row..last_row {
                    let row_start = (y * width) as usize;
                    for x in 0..width {
                        let index = row_start + x as usize;
                        let Some(&triangle) = gbuf.tri.get(index) else { continue };
                        if triangle == NO_TRI {
                            continue;
                        }

                        let Some(&[b1, b2]) = gbuf.bary.get(index) else { continue };
                        let Some([a, b, c]) = mesh.tri(triangle as usize) else { continue };
                        let (Some(&pa), Some(&pb), Some(&pc)) = (mesh.positions.get(a), mesh.positions.get(b), mesh.positions.get(c)) else {
                            continue;
                        };
                        let b0 = 1.0 - b1 - b2;
                        let position = (pa - origin) * b0 + (pb - origin) * b1 + (pc - origin) * b2;
                        if !position.is_finite() {
                            continue;
                        }

                        let area = triangle_areas.get(triangle as usize).copied().unwrap_or(MIN_TEXEL_AREA);
                        texels.push(index as u32);
                        positions.push(position.to_array());
                        areas.push(area);
                        area_sum += f64::from(area);
                    }
                }
                (texels, positions, areas, area_sum)
            })
            .collect();

        let total_texels: usize = bands.iter().map(|band| band.0.len()).sum();
        let mut texels = Vec::with_capacity(total_texels);
        let mut positions = Vec::with_capacity(total_texels);
        let mut areas = Vec::with_capacity(total_texels);
        let mut total_area = 0.0f64;
        for (band_texels, band_positions, band_areas, band_area) in bands {
            texels.extend(band_texels);
            positions.extend(band_positions);
            areas.extend(band_areas);
            total_area += band_area;
        }

        let texel_spacing = if total_texels > 0 && total_area.is_finite() && total_area > 0.0 { (total_area / total_texels as f64).sqrt() as f32 } else { 0.0 };
        SurfacePoints { texels, positions, areas, texel_spacing }
    }

    /// Approximate heap memory held by this table, in bytes
    pub(crate) fn bytes(&self) -> usize {
        self.texels.len().saturating_mul(size_of::<u32>() + size_of::<[f32; 3]>() + size_of::<f32>())
    }
}
