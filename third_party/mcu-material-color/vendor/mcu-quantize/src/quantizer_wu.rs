// <FILE>crates/mcu-quantize/src/quantizer_wu.rs</FILE> - <DESC>Wu color quantization algorithm</DESC>
// <VERS>VERSION: 1.3.0</VERS>
// <WCTX>Fix early break on failed cut to match reference behavior</WCTX>
// <CLOG>Change for loop to while loop, on failed cut set variance=0 and decrement index to retry other cubes instead of breaking</CLOG>

//! Wu's color quantization algorithm.
//!
//! An image quantizer that divides the image's pixels into clusters by
//! recursively cutting an RGB cube, based on the weight of pixels in each
//! area of the cube.
//!
//! The algorithm was described by Xiaolin Wu in Graphic Gems II, published
//! in 1991.

use mcu_utils::{blue_from_argb, green_from_argb, red_from_argb};

use crate::QuantizerMap;

const INDEX_BITS: usize = 5;
const SIDE_LENGTH: usize = 33; // (1 << INDEX_BITS) + 1
const TOTAL_SIZE: usize = 35937; // SIDE_LENGTH * SIDE_LENGTH * SIDE_LENGTH

/// Direction for cutting a box in the Wu algorithm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    Red,
    Green,
    Blue,
}

/// A box in RGB space used by the Wu algorithm.
#[derive(Debug, Clone, Default)]
struct Box {
    r0: usize,
    r1: usize,
    g0: usize,
    g1: usize,
    b0: usize,
    b1: usize,
    vol: usize,
}

/// Result of the maximize operation.
#[derive(Debug, Clone)]
struct MaximizeResult {
    cut_location: i32,
    maximum: f64,
}

/// Wu's color quantization algorithm implementation.
///
/// Divides an image's pixels into clusters by recursively cutting an RGB
/// cube, based on the weight of pixels in each area of the cube.
pub struct QuantizerWu {
    weights: Vec<i64>,
    moments_r: Vec<i64>,
    moments_g: Vec<i64>,
    moments_b: Vec<i64>,
    moments: Vec<f64>,
    cubes: Vec<Box>,
}

impl Default for QuantizerWu {
    fn default() -> Self {
        Self::new()
    }
}

impl QuantizerWu {
    /// Creates a new QuantizerWu instance.
    pub fn new() -> Self {
        Self {
            weights: Vec::new(),
            moments_r: Vec::new(),
            moments_g: Vec::new(),
            moments_b: Vec::new(),
            moments: Vec::new(),
            cubes: Vec::new(),
        }
    }

    /// Quantizes the given pixels into a set of representative colors.
    ///
    /// # Arguments
    /// * `pixels` - Colors in ARGB format
    /// * `max_colors` - The maximum number of colors to return
    ///
    /// # Returns
    /// A vector of colors in ARGB format representing the quantized palette.
    pub fn quantize(&mut self, pixels: &[u32], max_colors: usize) -> Vec<u32> {
        self.construct_histogram(pixels);
        self.compute_moments();
        let result_count = self.create_boxes(max_colors);
        self.create_result(result_count)
    }

    fn construct_histogram(&mut self, pixels: &[u32]) {
        self.weights = vec![0; TOTAL_SIZE];
        self.moments_r = vec![0; TOTAL_SIZE];
        self.moments_g = vec![0; TOTAL_SIZE];
        self.moments_b = vec![0; TOTAL_SIZE];
        self.moments = vec![0.0; TOTAL_SIZE];

        let count_by_color = QuantizerMap::quantize(pixels);

        for (&pixel, &count) in &count_by_color {
            let red = red_from_argb(pixel) as usize;
            let green = green_from_argb(pixel) as usize;
            let blue = blue_from_argb(pixel) as usize;

            let bits_to_remove = 8 - INDEX_BITS;
            let i_r = (red >> bits_to_remove) + 1;
            let i_g = (green >> bits_to_remove) + 1;
            let i_b = (blue >> bits_to_remove) + 1;
            let index = Self::get_index(i_r, i_g, i_b);

            let count = count as i64;
            self.weights[index] += count;
            self.moments_r[index] += count * red as i64;
            self.moments_g[index] += count * green as i64;
            self.moments_b[index] += count * blue as i64;
            self.moments[index] += count as f64 * (red * red + green * green + blue * blue) as f64;
        }
    }

    fn compute_moments(&mut self) {
        for r in 1..SIDE_LENGTH {
            let mut area = vec![0i64; SIDE_LENGTH];
            let mut area_r = vec![0i64; SIDE_LENGTH];
            let mut area_g = vec![0i64; SIDE_LENGTH];
            let mut area_b = vec![0i64; SIDE_LENGTH];
            let mut area2 = vec![0.0f64; SIDE_LENGTH];

            for g in 1..SIDE_LENGTH {
                let mut line = 0i64;
                let mut line_r = 0i64;
                let mut line_g = 0i64;
                let mut line_b = 0i64;
                let mut line2 = 0.0f64;

                for b in 1..SIDE_LENGTH {
                    let index = Self::get_index(r, g, b);
                    line += self.weights[index];
                    line_r += self.moments_r[index];
                    line_g += self.moments_g[index];
                    line_b += self.moments_b[index];
                    line2 += self.moments[index];

                    area[b] += line;
                    area_r[b] += line_r;
                    area_g[b] += line_g;
                    area_b[b] += line_b;
                    area2[b] += line2;

                    let previous_index = Self::get_index(r - 1, g, b);
                    self.weights[index] = self.weights[previous_index] + area[b];
                    self.moments_r[index] = self.moments_r[previous_index] + area_r[b];
                    self.moments_g[index] = self.moments_g[previous_index] + area_g[b];
                    self.moments_b[index] = self.moments_b[previous_index] + area_b[b];
                    self.moments[index] = self.moments[previous_index] + area2[b];
                }
            }
        }
    }

    fn create_boxes(&mut self, max_colors: usize) -> usize {
        self.cubes = (0..max_colors).map(|_| Box::default()).collect();
        let mut volume_variance = vec![0.0f64; max_colors];

        self.cubes[0].r0 = 0;
        self.cubes[0].g0 = 0;
        self.cubes[0].b0 = 0;
        self.cubes[0].r1 = SIDE_LENGTH - 1;
        self.cubes[0].g1 = SIDE_LENGTH - 1;
        self.cubes[0].b1 = SIDE_LENGTH - 1;

        let mut generated_color_count = max_colors;
        let mut next = 0usize;

        let mut i = 1usize;
        while i < max_colors {
            let cut_succeeded = self.cut(next, i);
            if cut_succeeded {
                volume_variance[next] = if self.cubes[next].vol > 1 {
                    self.variance(&self.cubes[next].clone())
                } else {
                    0.0
                };
                volume_variance[i] = if self.cubes[i].vol > 1 {
                    self.variance(&self.cubes[i].clone())
                } else {
                    0.0
                };
            } else {
                // Cut failed: set variance to 0 for the current cube so it won't be selected again
                // Reference behavior (TypeScript quantizer_wu.ts:140-149):
                //   if (!cut) { cubes[i].variance = 0; i--; /* continues loop */ }
                // The i-- compensates for the i++ at end of for loop, so i stays the same
                // and the "find next cube" logic runs to select a different cube to cut
                volume_variance[next] = 0.0;
                // Don't increment i - we haven't successfully created a new box
                // Fall through to the "find next" logic below
            }

            next = 0;
            let mut temp = volume_variance[0];
            #[allow(clippy::needless_range_loop)]
            for j in 1..=i {
                if volume_variance[j] > temp {
                    temp = volume_variance[j];
                    next = j;
                }
            }
            if temp <= 0.0 {
                generated_color_count = i + 1;
                break;
            }

            // Only increment i if cut succeeded (we created a new box)
            if cut_succeeded {
                i += 1;
            }
        }

        generated_color_count
    }

    fn create_result(&self, color_count: usize) -> Vec<u32> {
        let mut colors = Vec::new();

        for i in 0..color_count {
            let cube = &self.cubes[i];
            let weight = self.volume(cube, &self.weights);
            if weight > 0.0 {
                let r = (self.volume(cube, &self.moments_r) / weight).round() as u32;
                let g = (self.volume(cube, &self.moments_g) / weight).round() as u32;
                let b = (self.volume(cube, &self.moments_b) / weight).round() as u32;
                let color = 0xFF000000 | ((r & 0xFF) << 16) | ((g & 0xFF) << 8) | (b & 0xFF);
                colors.push(color);
            }
        }

        colors
    }

    fn variance(&self, cube: &Box) -> f64 {
        let dr = self.volume(cube, &self.moments_r);
        let dg = self.volume(cube, &self.moments_g);
        let db = self.volume(cube, &self.moments_b);

        let xx = self.moments[Self::get_index(cube.r1, cube.g1, cube.b1)]
            - self.moments[Self::get_index(cube.r1, cube.g1, cube.b0)]
            - self.moments[Self::get_index(cube.r1, cube.g0, cube.b1)]
            + self.moments[Self::get_index(cube.r1, cube.g0, cube.b0)]
            - self.moments[Self::get_index(cube.r0, cube.g1, cube.b1)]
            + self.moments[Self::get_index(cube.r0, cube.g1, cube.b0)]
            + self.moments[Self::get_index(cube.r0, cube.g0, cube.b1)]
            - self.moments[Self::get_index(cube.r0, cube.g0, cube.b0)];

        let hypotenuse = dr * dr + dg * dg + db * db;
        let volume = self.volume(cube, &self.weights);
        xx - hypotenuse / volume
    }

    fn cut(&mut self, one_idx: usize, two_idx: usize) -> bool {
        let one = self.cubes[one_idx].clone();

        let whole_r = self.volume(&one, &self.moments_r);
        let whole_g = self.volume(&one, &self.moments_g);
        let whole_b = self.volume(&one, &self.moments_b);
        let whole_w = self.volume(&one, &self.weights);

        let max_r_result = self.maximize(
            &one,
            Direction::Red,
            one.r0 + 1,
            one.r1,
            whole_r,
            whole_g,
            whole_b,
            whole_w,
        );
        let max_g_result = self.maximize(
            &one,
            Direction::Green,
            one.g0 + 1,
            one.g1,
            whole_r,
            whole_g,
            whole_b,
            whole_w,
        );
        let max_b_result = self.maximize(
            &one,
            Direction::Blue,
            one.b0 + 1,
            one.b1,
            whole_r,
            whole_g,
            whole_b,
            whole_w,
        );

        let max_r = max_r_result.maximum;
        let max_g = max_g_result.maximum;
        let max_b = max_b_result.maximum;

        let direction;
        if max_r >= max_g && max_r >= max_b {
            if max_r_result.cut_location < 0 {
                return false;
            }
            direction = Direction::Red;
        } else if max_g >= max_r && max_g >= max_b {
            direction = Direction::Green;
        } else {
            direction = Direction::Blue;
        }

        self.cubes[two_idx].r1 = one.r1;
        self.cubes[two_idx].g1 = one.g1;
        self.cubes[two_idx].b1 = one.b1;

        match direction {
            Direction::Red => {
                self.cubes[one_idx].r1 = max_r_result.cut_location as usize;
                self.cubes[two_idx].r0 = self.cubes[one_idx].r1;
                self.cubes[two_idx].g0 = one.g0;
                self.cubes[two_idx].b0 = one.b0;
            }
            Direction::Green => {
                self.cubes[one_idx].g1 = max_g_result.cut_location as usize;
                self.cubes[two_idx].r0 = one.r0;
                self.cubes[two_idx].g0 = self.cubes[one_idx].g1;
                self.cubes[two_idx].b0 = one.b0;
            }
            Direction::Blue => {
                self.cubes[one_idx].b1 = max_b_result.cut_location as usize;
                self.cubes[two_idx].r0 = one.r0;
                self.cubes[two_idx].g0 = one.g0;
                self.cubes[two_idx].b0 = self.cubes[one_idx].b1;
            }
        }

        self.cubes[one_idx].vol = (self.cubes[one_idx].r1 - self.cubes[one_idx].r0)
            * (self.cubes[one_idx].g1 - self.cubes[one_idx].g0)
            * (self.cubes[one_idx].b1 - self.cubes[one_idx].b0);
        self.cubes[two_idx].vol = (self.cubes[two_idx].r1 - self.cubes[two_idx].r0)
            * (self.cubes[two_idx].g1 - self.cubes[two_idx].g0)
            * (self.cubes[two_idx].b1 - self.cubes[two_idx].b0);

        true
    }

    #[allow(clippy::too_many_arguments)]
    fn maximize(
        &self,
        cube: &Box,
        direction: Direction,
        first: usize,
        last: usize,
        whole_r: f64,
        whole_g: f64,
        whole_b: f64,
        whole_w: f64,
    ) -> MaximizeResult {
        let bottom_r = self.bottom(cube, direction, &self.moments_r);
        let bottom_g = self.bottom(cube, direction, &self.moments_g);
        let bottom_b = self.bottom(cube, direction, &self.moments_b);
        let bottom_w = self.bottom(cube, direction, &self.weights);

        let mut max = 0.0f64;
        let mut cut = -1i32;

        for i in first..last {
            let mut half_r = bottom_r + self.top(cube, direction, i, &self.moments_r);
            let mut half_g = bottom_g + self.top(cube, direction, i, &self.moments_g);
            let mut half_b = bottom_b + self.top(cube, direction, i, &self.moments_b);
            let mut half_w = bottom_w + self.top(cube, direction, i, &self.weights);

            if half_w == 0.0 {
                continue;
            }

            let temp_numerator = half_r * half_r + half_g * half_g + half_b * half_b;
            let temp_denominator = half_w;
            let mut temp = temp_numerator / temp_denominator;

            half_r = whole_r - half_r;
            half_g = whole_g - half_g;
            half_b = whole_b - half_b;
            half_w = whole_w - half_w;

            if half_w == 0.0 {
                continue;
            }

            let temp_numerator = half_r * half_r + half_g * half_g + half_b * half_b;
            let temp_denominator = half_w;
            temp += temp_numerator / temp_denominator;

            if temp > max {
                max = temp;
                cut = i as i32;
            }
        }

        MaximizeResult {
            cut_location: cut,
            maximum: max,
        }
    }

    fn volume(&self, cube: &Box, moment: &[i64]) -> f64 {
        (moment[Self::get_index(cube.r1, cube.g1, cube.b1)]
            - moment[Self::get_index(cube.r1, cube.g1, cube.b0)]
            - moment[Self::get_index(cube.r1, cube.g0, cube.b1)]
            + moment[Self::get_index(cube.r1, cube.g0, cube.b0)]
            - moment[Self::get_index(cube.r0, cube.g1, cube.b1)]
            + moment[Self::get_index(cube.r0, cube.g1, cube.b0)]
            + moment[Self::get_index(cube.r0, cube.g0, cube.b1)]
            - moment[Self::get_index(cube.r0, cube.g0, cube.b0)]) as f64
    }

    fn bottom(&self, cube: &Box, direction: Direction, moment: &[i64]) -> f64 {
        match direction {
            Direction::Red => {
                (-moment[Self::get_index(cube.r0, cube.g1, cube.b1)]
                    + moment[Self::get_index(cube.r0, cube.g1, cube.b0)]
                    + moment[Self::get_index(cube.r0, cube.g0, cube.b1)]
                    - moment[Self::get_index(cube.r0, cube.g0, cube.b0)]) as f64
            }
            Direction::Green => {
                (-moment[Self::get_index(cube.r1, cube.g0, cube.b1)]
                    + moment[Self::get_index(cube.r1, cube.g0, cube.b0)]
                    + moment[Self::get_index(cube.r0, cube.g0, cube.b1)]
                    - moment[Self::get_index(cube.r0, cube.g0, cube.b0)]) as f64
            }
            Direction::Blue => {
                (-moment[Self::get_index(cube.r1, cube.g1, cube.b0)]
                    + moment[Self::get_index(cube.r1, cube.g0, cube.b0)]
                    + moment[Self::get_index(cube.r0, cube.g1, cube.b0)]
                    - moment[Self::get_index(cube.r0, cube.g0, cube.b0)]) as f64
            }
        }
    }

    fn top(&self, cube: &Box, direction: Direction, position: usize, moment: &[i64]) -> f64 {
        match direction {
            Direction::Red => {
                (moment[Self::get_index(position, cube.g1, cube.b1)]
                    - moment[Self::get_index(position, cube.g1, cube.b0)]
                    - moment[Self::get_index(position, cube.g0, cube.b1)]
                    + moment[Self::get_index(position, cube.g0, cube.b0)]) as f64
            }
            Direction::Green => {
                (moment[Self::get_index(cube.r1, position, cube.b1)]
                    - moment[Self::get_index(cube.r1, position, cube.b0)]
                    - moment[Self::get_index(cube.r0, position, cube.b1)]
                    + moment[Self::get_index(cube.r0, position, cube.b0)]) as f64
            }
            Direction::Blue => {
                (moment[Self::get_index(cube.r1, cube.g1, position)]
                    - moment[Self::get_index(cube.r1, cube.g0, position)]
                    - moment[Self::get_index(cube.r0, cube.g1, position)]
                    + moment[Self::get_index(cube.r0, cube.g0, position)]) as f64
            }
        }
    }

    #[inline]
    fn get_index(r: usize, g: usize, b: usize) -> usize {
        (r << (INDEX_BITS * 2)) + (r << (INDEX_BITS + 1)) + r + (g << INDEX_BITS) + g + b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: u32 = 0xFFFF0000;
    const GREEN: u32 = 0xFF00FF00;
    const BLUE: u32 = 0xFF0000FF;

    #[test]
    fn test_quantize_single_red() {
        let mut wu = QuantizerWu::new();
        let result = wu.quantize(&[RED], 128);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], RED);
    }

    #[test]
    fn test_quantize_single_green() {
        let mut wu = QuantizerWu::new();
        let result = wu.quantize(&[GREEN], 128);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], GREEN);
    }

    #[test]
    fn test_quantize_single_blue() {
        let mut wu = QuantizerWu::new();
        let result = wu.quantize(&[BLUE], 128);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], BLUE);
    }

    #[test]
    fn test_quantize_multiple_same_color() {
        let mut wu = QuantizerWu::new();
        let result = wu.quantize(&[RED, RED, RED, RED, RED], 128);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], RED);
    }

    #[test]
    fn test_quantize_two_colors() {
        let mut wu = QuantizerWu::new();
        let result = wu.quantize(&[RED, RED, GREEN, GREEN, GREEN], 128);
        assert_eq!(result.len(), 2);
        assert!(result.contains(&RED));
        assert!(result.contains(&GREEN));
    }

    #[test]
    fn test_quantize_three_colors() {
        let mut wu = QuantizerWu::new();
        let result = wu.quantize(&[RED, GREEN, BLUE], 128);
        assert_eq!(result.len(), 3);
        assert!(result.contains(&RED));
        assert!(result.contains(&GREEN));
        assert!(result.contains(&BLUE));
    }

    #[test]
    fn test_quantize_max_colors_limit() {
        let mut wu = QuantizerWu::new();
        let result = wu.quantize(&[RED, GREEN, BLUE], 2);
        assert!(result.len() <= 2);
    }

    #[test]
    fn test_get_index_deterministic() {
        // Test that the index calculation is deterministic
        let idx1 = QuantizerWu::get_index(5, 10, 15);
        let idx2 = QuantizerWu::get_index(5, 10, 15);
        assert_eq!(idx1, idx2);
    }

    #[test]
    fn test_get_index_unique() {
        // Different inputs should give different indices
        let idx1 = QuantizerWu::get_index(1, 2, 3);
        let idx2 = QuantizerWu::get_index(3, 2, 1);
        assert_ne!(idx1, idx2);
    }
}

// <FILE>crates/mcu-quantize/src/quantizer_wu.rs</FILE> - <DESC>Wu color quantization algorithm</DESC>
// <VERS>END OF VERSION: 1.3.0</VERS>
