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
            0,255,255,255,255,
            255,0,0,0,255,
            255,0,0,0,255,
            255,0,0,0,255,
            255,255,255,255,0,
        ]);
        let image = threshold_bgra(5, 5, &source, ThresholdOptions {
            threshold: 127, minimum_component_pixels: 2, invert: false,
        }).unwrap();
        assert_eq!(&image.bgra[0..4], &[255,255,255,255]);
        assert_eq!(&image.bgra[96..100], &[255,255,255,255]);
        assert_eq!(&image.bgra[24..28], &[0,0,0,255]);
    }

    #[test]
    fn invert_swaps_foreground_and_background() {
        let image = threshold_bgra(2, 1, &pixels(&[0,255]), ThresholdOptions {
            threshold: 127, minimum_component_pixels: 0, invert: true,
        }).unwrap();
        assert_eq!(image.bgra, pixels(&[255,0]));
    }

    #[test]
    fn rejects_invalid_dimensions() {
        assert!(threshold_bgra(2, 2, &[0; 4], ThresholdOptions::default()).is_err());
    }
}
