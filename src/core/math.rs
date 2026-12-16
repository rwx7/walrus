// base-only build: items used solely by wallpaper-gated commands

#![cfg_attr(not(feature = "wallpaper"), allow(dead_code))]
pub struct UnitBezier {
    ax: f64,
    bx: f64,
    cx: f64,
    ay: f64,
    by: f64,
    cy: f64,
}

/// CSS Standard (1e-6 to 1e-7): This is the "sweet spot" for UI animations. It's precise enough that the human eye cannot detect any error on a 4K display, but fast enough to run in a few microseconds.
const EPSILON_CSS_STANDARD: f64 = 1.0 / 1_000_000.0;

impl UnitBezier {
    /// p1x, p1y, p2x, p2y are the control points from cubic-bezier.com
    /// P0 is fixed at (0,0) and P3 is fixed at (1,1)
    pub fn new(p1x: f64, p1y: f64, p2x: f64, p2y: f64) -> Self {
        let cx = 3.0 * p1x;
        let bx = 3.0 * (p2x - p1x) - cx;
        let ax = 1.0 - cx - bx;

        let cy = 3.0 * p1y;
        let by = 3.0 * (p2y - p1y) - cy;
        let ay = 1.0 - cy - by;

        Self {
            ax,
            bx,
            cx,
            ay,
            by,
            cy,
        }
    }

    #[allow(dead_code)]
    pub fn from_easing_str(s: &str) -> Option<Self> {
        s.parse::<EasingCurve>().ok().map(Self::from_easing_curve)
    }

    #[allow(dead_code)]
    pub fn from_easing_curve(curve: EasingCurve) -> Self {
        let (p1x, p1y, p2x, p2y) = curve.control_points();
        Self::new(p1x, p1y, p2x, p2y)
    }

    fn sample_curve_x(&self, t: f64) -> f64 {
        ((self.ax * t + self.bx) * t + self.cx) * t
    }

    fn sample_curve_y(&self, t: f64) -> f64 {
        ((self.ay * t + self.by) * t + self.cy) * t
    }

    fn sample_curve_derivative_x(&self, t: f64) -> f64 {
        (3.0 * self.ax * t + 2.0 * self.bx) * t + self.cx
    }

    /// The core function: given x (time), find y (progress)
    /// x range is [0, 1], y range is [0, 1]
    pub fn solve(&self, x: f64) -> f64 {
        self.sample_curve_y(self.solve_t_for_x(x, EPSILON_CSS_STANDARD))
    }

    #[allow(dead_code)]
    pub fn solve_eps(&self, x: f64, epsilon: f64) -> f64 {
        self.sample_curve_y(self.solve_t_for_x(x, epsilon))
    }

    fn solve_t_for_x(&self, x: f64, epsilon: f64) -> f64 {
        let mut t_guess = x;

        // 1. Try Newton-Raphson iteration (usually converges in ~4-8 steps)
        for _ in 0..8 {
            let x_guess = self.sample_curve_x(t_guess) - x;
            if x_guess.abs() < epsilon {
                return t_guess;
            }
            let d2 = self.sample_curve_derivative_x(t_guess);
            if d2.abs() < 1e-6 {
                break;
            }
            t_guess -= x_guess / d2;
        }

        // 2. Fallback to Binary Search (Bisection) if Newton fails
        let (mut low, mut high) = (0.0, 1.0);
        t_guess = x;

        while low < high {
            let x_guess = self.sample_curve_x(t_guess);
            if (x_guess - x).abs() < epsilon {
                return t_guess;
            }
            if x > x_guess {
                low = t_guess;
            } else {
                high = t_guess;
            }
            t_guess = (high + low) * 0.5;
        }
        t_guess
    }
}

#[allow(dead_code)]
pub fn solve_curve(x: f64, points: EasingCurve) -> f64 {
    let bezier = UnitBezier::from_easing_curve(points);
    bezier.solve(x)
}

pub fn solve_points(x: f64, points: (f64, f64, f64, f64)) -> f64 {
    let bezier = UnitBezier::new(points.0, points.1, points.2, points.3);
    bezier.solve(x)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EasingCurve {
    Linear,
    Ease,
    EaseInQuad,
    EaseInCubic,
    EaseInQuart,
    EaseInQuint,
    EaseInSine,
    EaseInExpo,
    EaseInCirc,
    EaseInBack,
    EaseOutQuad,
    EaseOutCubic,
    EaseOutQuart,
    EaseOutQuint,
    EaseOutSine,
    EaseOutExpo,
    EaseOutCirc,
    EaseOutBack,
    EaseInOutQuad,
    EaseInOutCubic,
    EaseInOutQuart,
    EaseInOutQuint,
    EaseInOutSine,
    EaseInOutExpo,
    EaseInOutCirc,
    EaseInOutBack,
}

impl EasingCurve {
    pub fn control_points(self) -> (f64, f64, f64, f64) {
        match self {
            Self::Linear => (0.0, 0.0, 1.0, 1.0),
            Self::Ease => (0.25, 0.1, 0.25, 1.0),
            Self::EaseInQuad => (0.55, 0.085, 0.68, 0.53),
            Self::EaseInCubic => (0.55, 0.055, 0.675, 0.19),
            Self::EaseInQuart => (0.895, 0.03, 0.685, 0.22),
            Self::EaseInQuint => (0.755, 0.05, 0.855, 0.06),
            Self::EaseInSine => (0.47, 0.0, 0.745, 0.715),
            Self::EaseInExpo => (0.95, 0.05, 0.795, 0.035),
            Self::EaseInCirc => (0.6, 0.04, 0.98, 0.335),
            Self::EaseInBack => (0.6, -0.28, 0.735, 0.045),
            Self::EaseOutQuad => (0.25, 0.46, 0.45, 0.94),
            Self::EaseOutCubic => (0.215, 0.61, 0.355, 1.0),
            Self::EaseOutQuart => (0.165, 0.84, 0.44, 1.0),
            Self::EaseOutQuint => (0.23, 1.0, 0.32, 1.0),
            Self::EaseOutSine => (0.39, 0.575, 0.565, 1.0),
            Self::EaseOutExpo => (0.19, 1.0, 0.22, 1.0),
            Self::EaseOutCirc => (0.075, 0.82, 0.165, 1.0),
            Self::EaseOutBack => (0.175, 0.885, 0.32, 1.275),
            Self::EaseInOutQuad => (0.455, 0.03, 0.515, 0.955),
            Self::EaseInOutCubic => (0.645, 0.045, 0.355, 1.0),
            Self::EaseInOutQuart => (0.77, 0.0, 0.175, 1.0),
            Self::EaseInOutQuint => (0.86, 0.0, 0.07, 1.0),
            Self::EaseInOutSine => (0.445, 0.05, 0.55, 0.95),
            Self::EaseInOutExpo => (1.0, 0.0, 0.0, 1.0),
            Self::EaseInOutCirc => (0.785, 0.135, 0.15, 0.86),
            Self::EaseInOutBack => (0.68, -0.55, 0.265, 1.55),
        }
    }
}

impl std::str::FromStr for EasingCurve {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "linear" => Ok(Self::Linear),
            "ease" => Ok(Self::Ease),
            "ease_in_quad" => Ok(Self::EaseInQuad),
            "ease_in_cubic" => Ok(Self::EaseInCubic),
            "ease_in_quart" => Ok(Self::EaseInQuart),
            "ease_in_quint" => Ok(Self::EaseInQuint),
            "ease_in_sine" => Ok(Self::EaseInSine),
            "ease_in_expo" => Ok(Self::EaseInExpo),
            "ease_in_circ" => Ok(Self::EaseInCirc),
            "ease_in_back" => Ok(Self::EaseInBack),
            "ease_out_quad" => Ok(Self::EaseOutQuad),
            "ease_out_cubic" => Ok(Self::EaseOutCubic),
            "ease_out_quart" => Ok(Self::EaseOutQuart),
            "ease_out_quint" => Ok(Self::EaseOutQuint),
            "ease_out_sine" => Ok(Self::EaseOutSine),
            "ease_out_expo" => Ok(Self::EaseOutExpo),
            "ease_out_circ" => Ok(Self::EaseOutCirc),
            "ease_out_back" => Ok(Self::EaseOutBack),
            "ease_in_out_quad" => Ok(Self::EaseInOutQuad),
            "ease_in_out_cubic" => Ok(Self::EaseInOutCubic),
            "ease_in_out_quart" => Ok(Self::EaseInOutQuart),
            "ease_in_out_quint" => Ok(Self::EaseInOutQuint),
            "ease_in_out_sine" => Ok(Self::EaseInOutSine),
            "ease_in_out_expo" => Ok(Self::EaseInOutExpo),
            "ease_in_out_circ" => Ok(Self::EaseInOutCirc),
            "ease_in_out_back" => Ok(Self::EaseInOutBack),
            _ => Err(()),
        }
    }
}

/// Named easing curves: (p1x, p1y, p2x, p2y)
/// See https://easings.co
#[allow(dead_code)]
pub fn get_easing_curve(curve: EasingCurve) -> (f64, f64, f64, f64) {
    curve.control_points()
}


