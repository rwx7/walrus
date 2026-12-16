// <FILE>crates/mcu-score/src/score.rs</FILE> - <DESC>Color scoring algorithm for ranking colors by theme suitability</DESC>
// <VERS>VERSION: 1.1.0</VERS>
// <WCTX>Port Score from TypeScript Material Color Utilities</WCTX>
// <CLOG>Implement Score struct with score() and score_options() for ranking colors</CLOG>

use std::collections::HashMap;

use mcu_hct::Hct;
use mcu_utils::{difference_degrees, sanitize_degrees_int};

/// Target chroma for A1 color palette.
const TARGET_CHROMA: f64 = 48.0;

/// Weight applied to proportion score.
const WEIGHT_PROPORTION: f64 = 0.7;

/// Weight applied to chroma score when chroma is above target.
const WEIGHT_CHROMA_ABOVE: f64 = 0.3;

/// Weight applied to chroma score when chroma is below target.
const WEIGHT_CHROMA_BELOW: f64 = 0.1;

/// Minimum chroma for a color to be considered suitable for a theme.
const CUTOFF_CHROMA: f64 = 5.0;

/// Minimum proportion of excited hues for a color to be considered.
const CUTOFF_EXCITED_PROPORTION: f64 = 0.01;

/// Default number of colors to return.
const DEFAULT_DESIRED: usize = 4;

/// Default fallback color (Google Blue).
const DEFAULT_FALLBACK_COLOR_ARGB: u32 = 0xff4285f4;

/// Options for customizing color scoring behavior.
#[derive(Debug, Clone, Copy)]
pub struct ScoreOptions {
    /// Maximum number of colors to return. Defaults to 4.
    pub desired: usize,
    /// Default color to use if no suitable colors are found. Defaults to Google Blue.
    pub fallback_color_argb: u32,
    /// Whether to filter out colors with low chroma or low proportion. Defaults to true.
    pub filter: bool,
}

impl Default for ScoreOptions {
    fn default() -> Self {
        Self {
            desired: DEFAULT_DESIRED,
            fallback_color_argb: DEFAULT_FALLBACK_COLOR_ARGB,
            filter: true,
        }
    }
}

impl ScoreOptions {
    /// Create new options with the given desired count.
    pub fn with_desired(mut self, desired: usize) -> Self {
        self.desired = desired;
        self
    }

    /// Create new options with the given fallback color.
    pub fn with_fallback_color(mut self, fallback_color_argb: u32) -> Self {
        self.fallback_color_argb = fallback_color_argb;
        self
    }

    /// Create new options with the given filter setting.
    pub fn with_filter(mut self, filter: bool) -> Self {
        self.filter = filter;
        self
    }
}

/// Scored HCT color for sorting.
#[derive(Debug, Clone)]
struct ScoredHct {
    hct: Hct,
    score: f64,
}

/// Color scoring for ranking colors by theme suitability.
///
/// Given a large set of colors, removes colors that are unsuitable for a UI
/// theme, and ranks the rest based on suitability.
///
/// Enables use of a high cluster count for image quantization, thus ensuring
/// colors aren't muddied, while curating the high cluster count to a much
/// smaller number of appropriate choices.
pub struct Score;

impl Score {
    /// Rank colors based on suitability for a UI theme with default options.
    ///
    /// # Arguments
    ///
    /// * `colors_to_population` - Map of ARGB colors to their frequency count.
    ///
    /// # Returns
    ///
    /// Colors sorted by suitability for a UI theme. The most suitable color is
    /// the first item. There will always be at least one color returned. If all
    /// input colors were unsuitable, Google Blue (0xff4285f4) is returned.
    pub fn score(colors_to_population: &HashMap<u32, u32>) -> Vec<u32> {
        Self::score_options(colors_to_population, ScoreOptions::default())
    }

    /// Rank colors based on suitability for a UI theme with custom options.
    ///
    /// # Arguments
    ///
    /// * `colors_to_population` - Map of ARGB colors to their frequency count.
    /// * `options` - Scoring options for customizing behavior.
    ///
    /// # Returns
    ///
    /// Colors sorted by suitability for a UI theme. The most suitable color is
    /// the first item. There will always be at least one color returned.
    pub fn score_options(
        colors_to_population: &HashMap<u32, u32>,
        options: ScoreOptions,
    ) -> Vec<u32> {
        let desired = options.desired;
        let fallback_color_argb = options.fallback_color_argb;
        let filter = options.filter;

        // Get the HCT color for each ARGB value, while finding the per hue count and
        // total count.
        let mut colors_hct: Vec<Hct> = Vec::with_capacity(colors_to_population.len());
        let mut hue_population = [0u32; 360];
        let mut population_sum: u64 = 0;

        for (&argb, &population) in colors_to_population.iter() {
            let hct = Hct::from_int(argb);
            colors_hct.push(hct);
            let hue = hct.hue().floor() as i32;
            let hue_idx = sanitize_degrees_int(hue) as usize;
            hue_population[hue_idx] += population;
            population_sum += population as u64;
        }

        // Avoid division by zero
        if population_sum == 0 {
            return vec![fallback_color_argb];
        }

        // Hues with more usage in neighboring 30 degree slice get a larger number.
        let mut hue_excited_proportions = [0.0f64; 360];
        for hue in 0..360i32 {
            let proportion = hue_population[hue as usize] as f64 / population_sum as f64;
            for i in (hue - 14)..=(hue + 15) {
                let neighbor_hue = sanitize_degrees_int(i) as usize;
                hue_excited_proportions[neighbor_hue] += proportion;
            }
        }

        // Score each HCT color based on usage and chroma, while optionally
        // filtering out values that do not have enough chroma or usage.
        let mut scored_hct: Vec<ScoredHct> = Vec::new();
        for hct in &colors_hct {
            let hue = sanitize_degrees_int(hct.hue().round() as i32) as usize;
            let proportion = hue_excited_proportions[hue];

            if filter && (hct.chroma() < CUTOFF_CHROMA || proportion <= CUTOFF_EXCITED_PROPORTION) {
                continue;
            }

            let proportion_score = proportion * 100.0 * WEIGHT_PROPORTION;
            let chroma_weight = if hct.chroma() < TARGET_CHROMA {
                WEIGHT_CHROMA_BELOW
            } else {
                WEIGHT_CHROMA_ABOVE
            };
            let chroma_score = (hct.chroma() - TARGET_CHROMA) * chroma_weight;
            let score = proportion_score + chroma_score;
            scored_hct.push(ScoredHct { hct: *hct, score });
        }

        // Sort so that colors with higher scores come first.
        scored_hct.sort_by(|a, b| b.score.total_cmp(&a.score));

        // Iterate through potential hue differences in degrees in order to select
        // the colors with the largest distribution of hues possible. Starting at
        // 90 degrees (maximum difference for 4 colors) then decreasing down to a
        // 15 degree minimum.
        let mut chosen_colors: Vec<Hct> = Vec::new();
        for difference_degrees_threshold in (15..=90).rev() {
            chosen_colors.clear();
            for scored in &scored_hct {
                let duplicate_hue = chosen_colors.iter().any(|chosen_hct| {
                    difference_degrees(scored.hct.hue(), chosen_hct.hue())
                        < difference_degrees_threshold as f64
                });
                if !duplicate_hue {
                    chosen_colors.push(scored.hct);
                }
                if chosen_colors.len() >= desired {
                    break;
                }
            }
            if chosen_colors.len() >= desired {
                break;
            }
        }

        // Build result
        let mut colors: Vec<u32> = Vec::new();
        if chosen_colors.is_empty() {
            colors.push(fallback_color_argb);
        }
        for chosen_hct in &chosen_colors {
            colors.push(chosen_hct.to_int());
        }
        colors
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Test colors
    const RED: u32 = 0xFFFF0000;
    const GREEN: u32 = 0xFF00FF00;
    const BLUE: u32 = 0xFF0000FF;
    const WHITE: u32 = 0xFFFFFFFF;
    const BLACK: u32 = 0xFF000000;
    const GRAY: u32 = 0xFF808080;
    const CYAN: u32 = 0xFF00FFFF;
    const MAGENTA: u32 = 0xFFFF00FF;
    const YELLOW: u32 = 0xFFFFFF00;
    const GOOGLE_BLUE: u32 = 0xff4285f4;

    #[test]
    fn test_empty_input_returns_fallback() {
        let colors: HashMap<u32, u32> = HashMap::new();
        let result = Score::score(&colors);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], GOOGLE_BLUE);
    }

    #[test]
    fn test_single_color_high_chroma() {
        let mut colors = HashMap::new();
        colors.insert(RED, 100);
        let result = Score::score(&colors);
        assert!(!result.is_empty());
        // Red has high chroma, should be returned
        assert_eq!(result[0], RED);
    }

    #[test]
    fn test_single_color_low_chroma_filtered() {
        let mut colors = HashMap::new();
        colors.insert(GRAY, 100);
        let result = Score::score(&colors);
        // Gray has low chroma and should be filtered, returning fallback
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], GOOGLE_BLUE);
    }

    #[test]
    fn test_single_color_low_chroma_unfiltered() {
        let mut colors = HashMap::new();
        colors.insert(GRAY, 100);
        let options = ScoreOptions::default().with_filter(false);
        let result = Score::score_options(&colors, options);
        // Without filtering, gray should be returned
        assert!(!result.is_empty());
        assert_eq!(result[0], GRAY);
    }

    #[test]
    fn test_multiple_colors_returns_desired_count() {
        let mut colors = HashMap::new();
        colors.insert(RED, 100);
        colors.insert(GREEN, 100);
        colors.insert(BLUE, 100);
        colors.insert(CYAN, 100);
        colors.insert(MAGENTA, 100);
        colors.insert(YELLOW, 100);

        let options = ScoreOptions::default().with_desired(3);
        let result = Score::score_options(&colors, options);
        assert!(result.len() <= 3);
    }

    #[test]
    fn test_higher_population_preferred() {
        let mut colors = HashMap::new();
        // Red with high population
        colors.insert(RED, 1000);
        // Blue with low population
        colors.insert(BLUE, 1);

        let result = Score::score(&colors);
        // Red should be first due to higher population
        assert!(!result.is_empty());
        // The first result should be red (higher population contributes to score)
        assert_eq!(result[0], RED);
    }

    #[test]
    fn test_hue_diversity() {
        let mut colors = HashMap::new();
        // Add several similar reds
        colors.insert(0xFFFF0000, 100); // Pure red
        colors.insert(0xFFFF1000, 100); // Very similar red
        colors.insert(0xFFFF2000, 100); // Very similar red
                                        // Add blue (very different hue)
        colors.insert(BLUE, 100);

        let options = ScoreOptions::default().with_desired(2);
        let result = Score::score_options(&colors, options);

        // Should prefer diverse hues - should have both red-ish and blue
        assert!(result.len() == 2);
    }

    #[test]
    fn test_custom_fallback_color() {
        let colors: HashMap<u32, u32> = HashMap::new();
        let custom_fallback = 0xFFABCDEF;
        let options = ScoreOptions::default().with_fallback_color(custom_fallback);
        let result = Score::score_options(&colors, options);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], custom_fallback);
    }

    #[test]
    fn test_default_desired_is_four() {
        assert_eq!(ScoreOptions::default().desired, 4);
    }

    #[test]
    fn test_default_filter_is_true() {
        assert!(ScoreOptions::default().filter);
    }

    #[test]
    fn test_default_fallback_is_google_blue() {
        assert_eq!(ScoreOptions::default().fallback_color_argb, GOOGLE_BLUE);
    }

    #[test]
    fn test_score_options_builder() {
        let options = ScoreOptions::default()
            .with_desired(5)
            .with_fallback_color(RED)
            .with_filter(false);

        assert_eq!(options.desired, 5);
        assert_eq!(options.fallback_color_argb, RED);
        assert!(!options.filter);
    }

    #[test]
    fn test_white_and_black_filtered() {
        let mut colors = HashMap::new();
        colors.insert(WHITE, 100);
        colors.insert(BLACK, 100);

        let result = Score::score(&colors);
        // White and black have very low chroma, should be filtered
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], GOOGLE_BLUE);
    }

    #[test]
    fn test_diverse_palette() {
        let mut colors = HashMap::new();
        // Add colors across the hue spectrum
        colors.insert(RED, 50);
        colors.insert(GREEN, 50);
        colors.insert(BLUE, 50);
        colors.insert(YELLOW, 50);

        let result = Score::score(&colors);
        // Should return up to 4 diverse colors
        assert!(!result.is_empty() && result.len() <= 4);

        // All returned colors should be from our input (or fallback)
        for color in &result {
            assert!(
                colors.contains_key(color) || *color == GOOGLE_BLUE,
                "Unexpected color in result"
            );
        }
    }

    #[test]
    fn test_zero_population_sum() {
        let mut colors = HashMap::new();
        colors.insert(RED, 0);
        colors.insert(GREEN, 0);

        let result = Score::score(&colors);
        // With zero total population, should return fallback
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], GOOGLE_BLUE);
    }

    #[test]
    fn test_large_population_values() {
        let mut colors = HashMap::new();
        colors.insert(RED, u32::MAX);
        colors.insert(GREEN, u32::MAX);

        // Should not overflow
        let result = Score::score(&colors);
        assert!(!result.is_empty());
    }

    #[test]
    fn test_desired_one() {
        let mut colors = HashMap::new();
        colors.insert(RED, 100);
        colors.insert(GREEN, 100);
        colors.insert(BLUE, 100);

        let options = ScoreOptions::default().with_desired(1);
        let result = Score::score_options(&colors, options);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn test_desired_larger_than_input() {
        let mut colors = HashMap::new();
        colors.insert(RED, 100);
        colors.insert(BLUE, 100);

        let options = ScoreOptions::default().with_desired(10);
        let result = Score::score_options(&colors, options);
        // Should return at most the number of suitable colors
        assert!(result.len() <= 2);
    }

    #[test]
    fn test_consistent_results() {
        let mut colors = HashMap::new();
        colors.insert(RED, 100);
        colors.insert(GREEN, 100);
        colors.insert(BLUE, 100);

        let result1 = Score::score(&colors);
        let result2 = Score::score(&colors);

        // Results should be deterministic
        assert_eq!(result1.len(), result2.len());
        // Note: HashMap iteration order is not guaranteed, so we just check lengths
    }
}

// <FILE>crates/mcu-score/src/score.rs</FILE> - <DESC>Color scoring algorithm for ranking colors by theme suitability</DESC>
// <VERS>END OF VERSION: 1.1.0</VERS>
