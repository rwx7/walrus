// <FILE>crates/mcu-quantize/src/quantizer_wsmeans.rs</FILE> - <DESC>Weighted squared-means color quantizer</DESC>
// <VERS>VERSION: 1.1.1</VERS>
// <WCTX>Implement weighted squared-means K-Means color quantization</WCTX>
// <CLOG>Document deterministic seed as intentional deviation</CLOG>

//! Weighted squared-means (WsMeans) color quantizer.
//!
//! An image quantizer that improves on the speed of a standard K-Means algorithm
//! by implementing several optimizations, including deduping identical pixels
//! and a triangle inequality rule that reduces the number of comparisons needed
//! to identify which cluster a point should be moved to.
//!
//! This algorithm was designed by M. Emre Celebi, and was found in their 2011
//! paper, Improving the Performance of K-Means for Color Quantization.
//! <https://arxiv.org/abs/1101.0395>

use std::collections::HashMap;

use crate::{LabPointProvider, PointProvider};

const MAX_ITERATIONS: usize = 10;
const MIN_MOVEMENT_DISTANCE: f64 = 3.0;

/// A wrapper for maintaining a table of distances between K-Means clusters.
#[derive(Debug, Clone)]
struct DistanceAndIndex {
    distance: f64,
    index: usize,
}

impl Default for DistanceAndIndex {
    fn default() -> Self {
        Self {
            distance: -1.0,
            index: 0,
        }
    }
}

impl PartialEq for DistanceAndIndex {
    fn eq(&self, other: &Self) -> bool {
        self.distance == other.distance
    }
}

impl Eq for DistanceAndIndex {}

impl PartialOrd for DistanceAndIndex {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for DistanceAndIndex {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.distance.total_cmp(&other.distance)
    }
}

/// Weighted squared-means color quantization algorithm.
///
/// Improves on K-Means with optimizations including pixel deduplication
/// and triangle inequality-based cluster assignment.
pub struct QuantizerWsmeans;

impl QuantizerWsmeans {
    /// Quantizes the given pixels using weighted squared-means K-Means.
    ///
    /// # Arguments
    /// * `input_pixels` - Colors in ARGB format
    /// * `starting_clusters` - Initial cluster centroids from Wu quantization.
    ///   Passing an empty slice is fine; the implementation will create its own
    ///   initial state that leads to reproducible results for the same inputs.
    /// * `max_colors` - The maximum number of colors to return
    ///
    /// # Returns
    /// A HashMap with keys of ARGB colors and values of the number of pixels
    /// in the original image that correspond to the quantized color.
    pub fn quantize(
        input_pixels: &[u32],
        starting_clusters: &[u32],
        max_colors: usize,
    ) -> HashMap<u32, u32> {
        Self::quantize_with_seed(input_pixels, starting_clusters, max_colors, None)
    }

    /// Quantizes with an optional random seed for reproducible results.
    ///
    /// When `seed` is `Some`, the random number generator is seeded for
    /// deterministic behavior. When `None`, uses a default seed of `0x5678_9ABC`
    /// for reproducibility.
    pub fn quantize_with_seed(
        input_pixels: &[u32],
        starting_clusters: &[u32],
        max_colors: usize,
        seed: Option<u64>,
    ) -> HashMap<u32, u32> {
        // Guard against max_colors == 0 to prevent modulo by zero and zero-sized allocations
        if max_colors == 0 {
            return HashMap::new();
        }

        // INTENTIONAL DEVIATION: Deterministic default seed
        // The TypeScript reference uses Math.random() for cluster initialization, but
        // this Rust implementation uses a fixed default seed for deterministic behavior.
        // Benefits:
        // - Reproducible results: same input always produces same output
        // - Consistent testing: unit tests produce reliable, repeatable results
        // - Easier debugging: non-determinism is a common source of hard-to-trace bugs
        // Callers can provide a custom seed via the `seed` parameter if different
        // (including pseudo-random) behavior is needed.
        let seed = seed.unwrap_or(0x5678_9ABC);
        let mut rng = SimpleRng::new(seed);

        let point_provider = LabPointProvider::new();

        // Build pixel histogram and unique point list
        let mut pixel_to_count: HashMap<u32, u32> = HashMap::new();
        let mut points: Vec<[f64; 3]> = Vec::new();
        let mut pixels: Vec<u32> = Vec::new();

        for &input_pixel in input_pixels {
            if let Some(count) = pixel_to_count.get_mut(&input_pixel) {
                *count += 1;
            } else {
                points.push(point_provider.from_int(input_pixel));
                pixels.push(input_pixel);
                pixel_to_count.insert(input_pixel, 1);
            }
        }

        let point_count = points.len();
        if point_count == 0 {
            return HashMap::new();
        }

        let counts: Vec<u32> = pixels
            .iter()
            .map(|p| *pixel_to_count.get(p).unwrap_or(&0))
            .collect();

        let mut cluster_count = max_colors.min(point_count);
        if !starting_clusters.is_empty() {
            cluster_count = cluster_count.min(starting_clusters.len());
        }

        // Initialize clusters from starting clusters
        let mut clusters: Vec<[f64; 3]> = starting_clusters
            .iter()
            .take(cluster_count)
            .map(|&c| point_provider.from_int(c))
            .collect();

        // Add additional random clusters if needed
        let additional_clusters_needed = cluster_count.saturating_sub(clusters.len());
        if starting_clusters.is_empty() && additional_clusters_needed > 0 {
            for _ in 0..additional_clusters_needed {
                let l = rng.next_f64() * 100.0;
                let a = rng.next_f64() * 201.0 - 100.0;
                let b = rng.next_f64() * 201.0 - 100.0;
                clusters.push([l, a, b]);
            }
        }

        // Initialize cluster assignments
        let mut cluster_indices: Vec<usize> = (0..point_count)
            .map(|_| (rng.next_u64() as usize) % cluster_count)
            .collect();

        // Initialize distance matrices
        let mut index_matrix: Vec<Vec<usize>> = vec![vec![0; cluster_count]; cluster_count];
        let mut distance_to_index_matrix: Vec<Vec<DistanceAndIndex>> =
            vec![vec![DistanceAndIndex::default(); cluster_count]; cluster_count];

        let mut pixel_count_sums: Vec<u32> = vec![0; cluster_count];

        for _iteration in 0..MAX_ITERATIONS {
            // Update distance matrix between clusters
            for i in 0..cluster_count {
                for j in (i + 1)..cluster_count {
                    let distance = point_provider.distance(clusters[i], clusters[j]);
                    distance_to_index_matrix[j][i].distance = distance;
                    distance_to_index_matrix[j][i].index = i;
                    distance_to_index_matrix[i][j].distance = distance;
                    distance_to_index_matrix[i][j].index = j;
                }
                // Sort by distance
                distance_to_index_matrix[i].sort();
                for j in 0..cluster_count {
                    index_matrix[i][j] = distance_to_index_matrix[i][j].index;
                }
            }

            // Reassign points to clusters
            let mut points_moved = 0;
            for i in 0..point_count {
                let point = points[i];
                let previous_cluster_index = cluster_indices[i];
                let previous_cluster = clusters[previous_cluster_index];
                let previous_distance = point_provider.distance(point, previous_cluster);

                let mut minimum_distance = previous_distance;
                let mut new_cluster_index: Option<usize> = None;

                for j in 0..cluster_count {
                    if distance_to_index_matrix[previous_cluster_index][j].distance
                        >= 4.0 * previous_distance
                    {
                        continue;
                    }
                    let distance = point_provider.distance(point, clusters[j]);
                    if distance < minimum_distance {
                        minimum_distance = distance;
                        new_cluster_index = Some(j);
                    }
                }

                if let Some(new_idx) = new_cluster_index {
                    let distance_change =
                        (minimum_distance.sqrt() - previous_distance.sqrt()).abs();
                    if distance_change > MIN_MOVEMENT_DISTANCE {
                        points_moved += 1;
                        cluster_indices[i] = new_idx;
                    }
                }
            }

            if points_moved == 0 && _iteration != 0 {
                break;
            }

            // Recalculate cluster centroids
            let mut component_a_sums: Vec<f64> = vec![0.0; cluster_count];
            let mut component_b_sums: Vec<f64> = vec![0.0; cluster_count];
            let mut component_c_sums: Vec<f64> = vec![0.0; cluster_count];

            for sum in pixel_count_sums.iter_mut() {
                *sum = 0;
            }

            for i in 0..point_count {
                let cluster_index = cluster_indices[i];
                let point = points[i];
                let count = counts[i];
                pixel_count_sums[cluster_index] += count;
                component_a_sums[cluster_index] += point[0] * count as f64;
                component_b_sums[cluster_index] += point[1] * count as f64;
                component_c_sums[cluster_index] += point[2] * count as f64;
            }

            for i in 0..cluster_count {
                let count = pixel_count_sums[i];
                if count == 0 {
                    clusters[i] = [0.0, 0.0, 0.0];
                    continue;
                }
                let a = component_a_sums[i] / count as f64;
                let b = component_b_sums[i] / count as f64;
                let c = component_c_sums[i] / count as f64;
                clusters[i] = [a, b, c];
            }
        }

        // Build result map
        let mut argb_to_population: HashMap<u32, u32> = HashMap::new();
        for i in 0..cluster_count {
            let count = pixel_count_sums[i];
            if count == 0 {
                continue;
            }

            let possible_new_cluster = point_provider.to_int(clusters[i]);
            if argb_to_population.contains_key(&possible_new_cluster) {
                continue;
            }

            argb_to_population.insert(possible_new_cluster, count);
        }

        argb_to_population
    }
}

/// Simple linear congruential generator for reproducible random numbers.
struct SimpleRng {
    state: u64,
}

impl SimpleRng {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        // LCG parameters from Numerical Recipes
        self.state = self.state.wrapping_mul(6364136223846793005).wrapping_add(1);
        self.state
    }

    fn next_f64(&mut self) -> f64 {
        (self.next_u64() as f64) / (u64::MAX as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: u32 = 0xFFFF0000;
    const GREEN: u32 = 0xFF00FF00;
    const BLUE: u32 = 0xFF0000FF;

    #[test]
    fn test_quantize_empty() {
        let result = QuantizerWsmeans::quantize(&[], &[], 128);
        assert!(result.is_empty());
    }

    #[test]
    fn test_quantize_max_colors_zero() {
        // Should return empty result without panicking (no modulo by zero or zero-sized alloc)
        let result = QuantizerWsmeans::quantize(&[RED, GREEN, BLUE], &[RED], 0);
        assert!(result.is_empty());
    }

    #[test]
    fn test_quantize_single_color() {
        let result = QuantizerWsmeans::quantize(&[RED], &[RED], 128);
        assert_eq!(result.len(), 1);
        assert_eq!(result.get(&RED), Some(&1));
    }

    #[test]
    fn test_quantize_single_color_no_starting_clusters() {
        let result = QuantizerWsmeans::quantize(&[RED], &[], 128);
        assert_eq!(result.len(), 1);
        assert_eq!(result.get(&RED), Some(&1));
    }

    #[test]
    fn test_quantize_multiple_same_color() {
        let result = QuantizerWsmeans::quantize(&[BLUE, BLUE, BLUE, BLUE, BLUE], &[BLUE], 128);
        assert_eq!(result.len(), 1);
        assert_eq!(result.get(&BLUE), Some(&5));
    }

    #[test]
    fn test_quantize_two_colors() {
        let result =
            QuantizerWsmeans::quantize(&[RED, RED, GREEN, GREEN, GREEN], &[RED, GREEN], 128);
        assert_eq!(result.len(), 2);
        assert_eq!(result.get(&RED), Some(&2));
        assert_eq!(result.get(&GREEN), Some(&3));
    }

    #[test]
    fn test_quantize_three_colors() {
        let result = QuantizerWsmeans::quantize(&[RED, GREEN, BLUE], &[RED, GREEN, BLUE], 128);
        assert_eq!(result.len(), 3);
        assert_eq!(result.get(&RED), Some(&1));
        assert_eq!(result.get(&GREEN), Some(&1));
        assert_eq!(result.get(&BLUE), Some(&1));
    }

    #[test]
    fn test_quantize_with_seed_reproducible() {
        let result1 =
            QuantizerWsmeans::quantize_with_seed(&[RED, GREEN, BLUE], &[], 3, Some(12345));
        let result2 =
            QuantizerWsmeans::quantize_with_seed(&[RED, GREEN, BLUE], &[], 3, Some(12345));
        assert_eq!(result1, result2);
    }

    #[test]
    fn test_simple_rng_deterministic() {
        let mut rng1 = SimpleRng::new(42);
        let mut rng2 = SimpleRng::new(42);
        for _ in 0..100 {
            assert_eq!(rng1.next_u64(), rng2.next_u64());
        }
    }

    #[test]
    fn test_simple_rng_f64_range() {
        let mut rng = SimpleRng::new(12345);
        for _ in 0..1000 {
            let val = rng.next_f64();
            assert!((0.0..=1.0).contains(&val));
        }
    }
}

// <FILE>crates/mcu-quantize/src/quantizer_wsmeans.rs</FILE> - <DESC>Weighted squared-means color quantizer</DESC>
// <VERS>END OF VERSION: 1.1.1</VERS>
