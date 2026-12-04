//! Stamp-oriented monochrome preprocessing before contour tracing.
//!
//! Converts grayscale/near-grayscale artwork to opaque black and white pixels.
//! Foreground is black. Small isolated foreground components can be removed
//! without changing enclosed counters or other background holes.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThresholdOptions {
    /// Pixels with luminance <= threshold become black.
    pub threshold: u8,
    /// Remove 8-connected black components smaller than this many pixels.
    /// Zero disables speckle removal.
    pub minimum_component_pixels: usize,
    /// Reverse foreground/background polarity after thresholding.
    pub invert: bool,
}

impl Default for ThresholdOptions {
    fn default() -> Self {
        Self { threshold: 128, minimum_component_pixels: 0, invert: false }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BinaryImage {
    pub width: usize,
    pub height: usize,
    /// Opaque BGRA pixels; each pixel is exactly black or white.
    pub bgra: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StampTraceOptions {
    pub threshold: u8,
    pub minimum_component_pixels: usize,
    pub invert: bool,
    /// Positive values thicken, negative values thin, zero preserves width.
    pub thickness_pixels: i32,
}
impl Default for StampTraceOptions {
    fn default() -> Self {
        Self { threshold: 128, minimum_component_pixels: 0, invert: false, thickness_pixels: 0 }
    }
}

/// Complete monochrome preparation pipeline used immediately before tracing.
pub fn prepare_stamp_bgra(width: usize, height: usize, bgra: &[u8], options: StampTraceOptions) -> Result<BinaryImage, String> {
    let binary = threshold_bgra(width, height, bgra, ThresholdOptions {
        threshold: options.threshold,
        minimum_component_pixels: options.minimum_component_pixels,
        invert: options.invert,
    })?;
    adjust_thickness(&binary, options.thickness_pixels)
}

/// Convert BGRA artwork into a strict black/white image.
///
/// Luminance uses integer Rec. 601 weights. Transparency is composited onto
/// white before thresholding, avoiding transparent black pixels becoming ink.
pub fn threshold_bgra(
    width: usize,
    height: usize,
    bgra: &[u8],
    options: ThresholdOptions,
) -> Result<BinaryImage, String> {
    if width == 0 || height == 0 || width.checked_mul(height) != Some(bgra.len() / 4) || bgra.len() % 4 != 0 {
        return Err("Stamp preprocessing requires exactly one BGRA pixel per image position.".into());
    }

    let mut black = vec![false; width * height];
    for (index, pixel) in bgra.chunks_exact(4).enumerate() {
        let alpha = pixel[3] as u32;
        let composite = |channel: u8| -> u32 {
            (channel as u32 * alpha + 255 * (255 - alpha) + 127) / 255
        };
        let b = composite(pixel[0]);
        let g = composite(pixel[1]);
        let r = composite(pixel[2]);
        let luminance = ((299 * r + 587 * g + 114 * b + 500) / 1000) as u8;
        let is_black = luminance <= options.threshold;
        black[index] = if options.invert { !is_black } else { is_black };
    }

    if options.minimum_component_pixels > 1 {
        remove_small_components(&mut black, width, height, options.minimum_component_pixels);
    }

    let mut output = Vec::with_capacity(bgra.len());
    for is_black in black {
        let value = if is_black { 0 } else { 255 };
        output.extend_from_slice(&[value, value, value, 255]);
    }
    Ok(BinaryImage { width, height, bgra: output })
}

/// Expand or contract black foreground regions by a circular pixel radius.
///
/// Positive values thicken strokes; negative values thin them. Zero returns
/// an exact copy. The operation is deliberately expressed in source pixels:
/// physical millimetres are undefined until the user chooses an output scale.
pub fn adjust_thickness(image: &BinaryImage, radius: i32) -> Result<BinaryImage, String> {
    let width = image.width;
    let height = image.height;
    if width == 0 || height == 0 || width.checked_mul(height) != Some(image.bgra.len() / 4) || image.bgra.len() % 4 != 0 {
        return Err("Stamp thickness correction requires a valid binary image.".into());
    }
    if radius == 0 { return Ok(image.clone()); }
    if radius.unsigned_abs() > 32 {
        return Err("Stamp thickness correction is limited to 32 source pixels.".into());
    }

    let source: Vec<bool> = image.bgra.chunks_exact(4).map(|p| p[0] < 128).collect();
    let r = radius.unsigned_abs() as i32;
    let mut output = Vec::with_capacity(image.bgra.len());
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            let mut value = radius < 0;
            'neighbors: for dy in -r..=r {
                for dx in -r..=r {
                    if dx * dx + dy * dy > r * r { continue; }
                    let nx = x + dx;
                    let ny = y + dy;
                    let neighbor = if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                        false
                    } else {
                        source[ny as usize * width + nx as usize]
                    };
                    if radius > 0 && neighbor { value = true; break 'neighbors; }
                    if radius < 0 && !neighbor { value = false; break 'neighbors; }
                }
            }
            let byte = if value { 0 } else { 255 };
            output.extend_from_slice(&[byte, byte, byte, 255]);
        }
    }
    Ok(BinaryImage { width, height, bgra: output })
}

fn remove_small_components(mask: &mut [bool], width: usize, height: usize, minimum: usize) {
    let mut visited = vec![false; mask.len()];
    let mut queue = Vec::new();
    let mut component = Vec::new();

    for start in 0..mask.len() {
        if !mask[start] || visited[start] { continue; }
        queue.clear();
        component.clear();
        queue.push(start);
        visited[start] = true;

        let mut cursor = 0;
        while cursor < queue.len() {
            let index = queue[cursor];
            cursor += 1;
            component.push(index);
            let x = index % width;
            let y = index / width;
            let y0 = y.saturating_sub(1);
            let y1 = (y + 1).min(height - 1);
            let x0 = x.saturating_sub(1);
            let x1 = (x + 1).min(width - 1);
            for ny in y0..=y1 {
                for nx in x0..=x1 {
                    let neighbor = ny * width + nx;
                    if mask[neighbor] && !visited[neighbor] {
                        visited[neighbor] = true;
                        queue.push(neighbor);
                    }
                }
            }
        }

        if component.len() < minimum {
            for &index in &component { mask[index] = false; }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixels(values: &[u8]) -> Vec<u8> {
        values.iter().flat_map(|&v| [v, v, v, 255]).collect()
    }

    #[test]
    fn complete_stamp_pipeline_combines_threshold_and_thickness() {
        let source = pixels(&[
            255,255,255,
            255,100,255,
            255,255,255,
        ]);
        let result = prepare_stamp_bgra(3, 3, &source, StampTraceOptions {
            threshold: 120, minimum_component_pixels: 0, invert: false, thickness_pixels: 1,
        }).unwrap();
        assert_eq!(result.bgra, pixels(&[255,0,255, 0,0,0, 255,0,255]));
    }

    #[test]
    fn threshold_converts_gray_to_strict_black_and_white() {
        let image = threshold_bgra(3, 1, &pixels(&[0, 128, 255]), ThresholdOptions {
            threshold: 128, minimum_component_pixels: 0, invert: false,
        }).unwrap();
        assert_eq!(image.bgra, pixels(&[0, 0, 255]));
    }

    #[test]
    fn transparent_black_is_treated_as_white_background() {
        let image = threshold_bgra(1, 1, &[0, 0, 0, 0], ThresholdOptions::default()).unwrap();
        assert_eq!(image.bgra, pixels(&[255]));
    }

    #[test]
    fn speckle_removal_keeps_large_shapes_and_removes_isolated_pixels() {
        let source = pixels(&[
            0,255,255,255,255,255,255,
            255,255,255,255,255,255,255,
            255,255,0,0,0,255,255,
            255,255,0,0,0,255,255,
            255,255,0,0,0,255,255,
            255,255,255,255,255,255,255,
            255,255,255,255,255,255,0,
        ]);
        let image = threshold_bgra(7, 7, &source, ThresholdOptions {
            threshold: 127, minimum_component_pixels: 2, invert: false,
        }).unwrap();
        assert_eq!(&image.bgra[0..4], &[255,255,255,255]);
        assert_eq!(&image.bgra[192..196], &[255,255,255,255]);
        assert_eq!(&image.bgra[96..100], &[0,0,0,255]);
    }

    #[test]
    fn invert_swaps_foreground_and_background() {
        let image = threshold_bgra(2, 1, &pixels(&[0,255]), ThresholdOptions {
            threshold: 127, minimum_component_pixels: 0, invert: true,
        }).unwrap();
        assert_eq!(image.bgra, pixels(&[255,0]));
    }

    #[test]
    fn positive_thickness_expands_black_foreground() {
        let source = threshold_bgra(3, 3, &pixels(&[
            255,255,255,
            255,0,255,
            255,255,255,
        ]), ThresholdOptions::default()).unwrap();
        let thick = adjust_thickness(&source, 1).unwrap();
        assert_eq!(thick.bgra, pixels(&[255,0,255, 0,0,0, 255,0,255]));
    }

    #[test]
    fn negative_thickness_contracts_black_foreground() {
        let source = threshold_bgra(5, 5, &pixels(&[
            0,0,0,0,0,
            0,0,0,0,0,
            0,0,0,0,0,
            0,0,0,0,0,
            0,0,0,0,0,
        ]), ThresholdOptions::default()).unwrap();
        let thin = adjust_thickness(&source, -1).unwrap();
        assert_eq!(thin.bgra, pixels(&[
            255,255,255,255,255,
            255,0,0,0,255,
            255,0,0,0,255,
            255,0,0,0,255,
            255,255,255,255,255,
        ]));
    }

    #[test]
    fn zero_thickness_is_an_exact_noop() {
        let source = threshold_bgra(2, 1, &pixels(&[0,255]), ThresholdOptions::default()).unwrap();
        assert_eq!(adjust_thickness(&source, 0).unwrap(), source);
    }

    #[test]
    fn rejects_invalid_dimensions() {
        assert!(threshold_bgra(2, 2, &[0; 4], ThresholdOptions::default()).is_err());
    }
}
