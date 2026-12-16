use crate::core::math::EasingCurve;
use crate::render::convert::{to_f64, to_vec_f64};
use minijinja::{Environment, Error as MjError, Value};

pub struct UnitBezier {
    ax: f64,
    bx: f64,
    cx: f64,
    ay: f64,
    by: f64,
    cy: f64,
}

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
    pub fn solve(&self, x: f64, epsilon: f64) -> f64 {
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

/// CSS Standard (1e-6 to 1e-7): This is the "sweet spot" for UI animations. It's precise enough that the human eye cannot detect any error on a 4K display, but fast enough to run in a few microseconds.
const EPSILON_CSS_STANDARD: f64 = 1.0 / 1_000_000.0;

/// Calculates a value between min and max based on the balance score using a cubic bezier curve.
/// t: 0.0 to 1.0, usually refers to a unit of time
pub fn ease_curve(t: f64, min: f64, max: f64, control_points: (f64, f64, f64, f64)) -> f64 {
    let curve = UnitBezier::new(
        control_points.0,
        control_points.1,
        control_points.2,
        control_points.3,
    );

    if t <= min {
        return min;
    }
    if t > max {
        return max;
    }

    let t_new = (t - min) / (max - min);
    let progress = curve.solve(t_new, EPSILON_CSS_STANDARD);
    min + progress * (max - min)
}

/// Helper function for easing filters with different scales
fn ease_with_scale(
    value: &Value,
    args: &[Value],
    scale: f64,
    filter_name: &str,
) -> Result<Value, MjError> {
    if args.is_empty() {
        return Err(MjError::new(
            minijinja::ErrorKind::InvalidOperation,
            format!(
                "{} requires at least 1 argument: name_or_vec (string or Vec<f64>), optionally followed by min (f64) and max (f64)",
                filter_name
            ),
        ));
    }

    let t = to_f64("t", Some(value))?;

    // Default min and max based on scale
    let min = if args.len() >= 2 {
        to_f64("min", args.get(1)).unwrap_or(0.0)
    } else {
        0.0
    };
    let max = if args.len() >= 3 {
        to_f64("max", args.get(2)).unwrap_or(scale)
    } else {
        scale
    };

    // Normalize inputs by dividing by scale
    let t_norm = t / scale;
    let min_norm = min / scale;
    let max_norm = max / scale;

    // Try to parse as named easing or vector
    let control_points = if let Some(name) = args[0].as_str() {
        // Named easing curve
        name.parse::<EasingCurve>().ok().map(|c| c.control_points()).ok_or_else(|| {
            MjError::new(
                minijinja::ErrorKind::InvalidOperation,
                format!("Unknown easing curve: '{}'. Use a named easing (e.g., 'ease_in_cubic') or provide a 4-element Vec<f64>", name),
            )
        })?
    } else {
        // Custom control points as vector
        let cp_vec = to_vec_f64("curve_points", args.first())?;
        if cp_vec.len() != 4 {
            return Err(MjError::new(
                minijinja::ErrorKind::InvalidOperation,
                "Control points must be a 4-element array [p1x, p1y, p2x, p2y]",
            ));
        }
        (cp_vec[0], cp_vec[1], cp_vec[2], cp_vec[3])
    };

    let eased_norm = ease_curve(t_norm, min_norm, max_norm, control_points);
    // Scale result back by multiplying by scale
    let eased = eased_norm * scale;
    Ok(Value::from(eased))
}

fn add_fn(args: &[Value]) -> Result<Value, MjError> {
    // unwrap or return error
    let a = to_f64("a", args.first())?;
    let b = to_f64("b", args.get(1))?;
    Ok(Value::from(a + b))
}

fn div_fn(args: &[Value]) -> Result<Value, MjError> {
    // unwrap or return error
    let a = to_f64("a", args.first())?;
    let b = to_f64("b", args.get(1))?;
    Ok(Value::from(a / b))
}

fn mul_fn(args: &[Value]) -> Result<Value, MjError> {
    // unwrap or return error
    let a = to_f64("a", args.first())?;
    let b = to_f64("b", args.get(1))?;
    Ok(Value::from(a * b))
}

fn sub_fn(args: &[Value]) -> Result<Value, MjError> {
    // unwrap or return error
    let a = to_f64("a", args.first())?;
    let b = to_f64("b", args.get(1))?;
    Ok(Value::from(a - b))
}

fn int_fn(args: &[Value]) -> Result<Value, MjError> {
    // unwrap or return error
    let a = to_f64("f", args.first())?;
    Ok(Value::from(a.round() as i64))
}

fn m_clamp(args: &[Value]) -> Result<Value, MjError> {
    let v = to_f64("value", args.first())?;
    let min = to_f64("min", args.get(1))?;
    let max = to_f64("max", args.get(2))?;

    let clamped = v.min(max).max(min);
    Ok(Value::from(clamped))
}

pub fn register_filters(env: &mut Environment<'_>) {
    // Add two numbers
    // Example: {{ 3 | m_add(2) }} -> 5.0
    register_filter_and_function!(env, "m_add", add_fn);

    // Divide two numbers
    // Example: {{ 10 | m_div(2) }} -> 5.0
    register_filter_and_function!(env, "m_div", div_fn);

    // Multiply two numbers
    // Example: {{ 3 | m_mul(4) }} -> 12.0
    register_filter_and_function!(env, "m_mul", mul_fn);

    // Subtract two numbers
    // Example: {{ 5 | m_sub(2) }} -> 3.0
    register_filter_and_function!(env, "m_sub", sub_fn);

    // Round number to nearest integer
    // Example: {{ 3.7 | m_int }} -> 4.0
    register_filter_and_function!(env, "m_int", int_fn);

    // Clamp value between min and max
    // Example: {{ 15 | m_clamp(0, 10) }} -> 10.0
    register_filter_and_function!(env, "m_clamp", m_clamp);

    // Calculates an interpolated value between min and max using an easing function defined
    // by cubic bezier curve. The curve can be specified by a named easing string (see easings.co)
    // or custom control points.
    //
    // NOTE: The inputs of t, min, max are [0, 1.0]. You must scale your inputs/outputs accordingly.
    //
    // Example: {{ 0.5 | m_ease("ease_in_cubic") }} -> 0.26 (min=0, max=1)
    // Example: {{ 0.5 | m_ease("ease_in_cubic", 0.2, 0.8) }} -> eased value between 0.2 and 0.8
    // Example: {{ 0.5 | m_ease([0.55, 0.055, 0.675, 0.19]) }} -> 0.26
    env.add_filter(
        "m_ease",
        |value: &Value, args: &[Value]| -> Result<Value, MjError> {
            ease_with_scale(value, args, 1.0, "m_ease")
        },
    );

    // Easing function with percentage scale (0-100)
    // Divides t, min, max by 100, applies easing, then multiplies result by 100
    // Example: {{ 50 | m_ease_100("ease_in_cubic") }} -> 26.0 (min=0, max=100)
    // Example: {{ 50 | m_ease_100("ease_in_cubic", 20, 80) }} -> eased value between 20 and 80
    env.add_filter(
        "m_ease_100",
        |value: &Value, args: &[Value]| -> Result<Value, MjError> {
            ease_with_scale(value, args, 100.0, "m_ease_100")
        },
    );

    // Easing function with permille scale (0-1000)
    // Divides t, min, max by 1000, applies easing, then multiplies result by 1000
    // Example: {{ 500 | m_ease_1000("ease_in_cubic") }} -> 260.0 (min=0, max=1000)
    // Example: {{ 500 | m_ease_1000("ease_in_cubic", 200, 800) }} -> eased value between 200 and 800
    env.add_filter(
        "m_ease_1000",
        |value: &Value, args: &[Value]| -> Result<Value, MjError> {
            ease_with_scale(value, args, 1000.0, "m_ease_1000")
        },
    );
}

#[cfg(test)]
mod tests {
    use crate::render::template::render;

    #[test]
    fn test_m_add() {
        assert_eq!(render("{{ 3 | m_add(2) }}").unwrap(), "5.0");
        assert_eq!(render("{{ 1.5 | m_add(2.5) }}").unwrap(), "4.0");
    }

    #[test]
    fn test_m_sub() {
        assert_eq!(render("{{ 5 | m_sub(2) }}").unwrap(), "3.0");
        assert_eq!(render("{{ 10.5 | m_sub(3.2) }}").unwrap(), "7.3");
    }

    #[test]
    fn test_m_mul() {
        assert_eq!(render("{{ 3 | m_mul(4) }}").unwrap(), "12.0");
        assert_eq!(render("{{ 2.5 | m_mul(3.0) }}").unwrap(), "7.5");
    }

    #[test]
    fn test_m_div() {
        assert_eq!(render("{{ 8 | m_div(2) }}").unwrap(), "4.0");
        assert_eq!(render("{{ 7.5 | m_div(2.5) }}").unwrap(), "3.0");
    }

    #[test]
    fn test_m_int() {
        assert_eq!(render("{{ 3.7 | m_int }}").unwrap(), "4");
        assert_eq!(render("{{ m_int(3.7) }}").unwrap(), "4");
        assert_eq!(render("{{ 2.3 | m_int }}").unwrap(), "2");
        assert_eq!(render("{{ m_int(2.3) }}").unwrap(), "2");
    }

    #[test]
    fn test_m_clamp() {
        assert_eq!(render("{{ 5 | m_clamp(0, 10) }}").unwrap(), "5.0");
        assert_eq!(render("{{ 15 | m_clamp(0, 10) }}").unwrap(), "10.0");
        assert_eq!(render("{{ -5 | m_clamp(0, 10) }}").unwrap(), "0.0");
    }

    #[test]
    fn test_m_ease_basic() {
        // Test with named easing - check that it's close to input value
        let result = render("{{ 0.5 | m_ease('linear') }}").unwrap();
        let parsed: f64 = result.trim().parse().unwrap();
        assert!((parsed - 0.5).abs() < 1e-6); // Allow small floating point error

        // Test with custom control points - just check it doesn't error
        let result = render("{{ 0.5 | m_ease([0.25, 0.1, 0.25, 1.0]) }}").unwrap();
        let parsed: f64 = result.trim().parse().unwrap();
        assert!((0.0..=1.0).contains(&parsed)); // Should be in valid range

        // Test with custom min/max
        let result = render("{{ 0.5 | m_ease('linear', 0.2, 0.8) }}").unwrap();
        let parsed: f64 = result.trim().parse().unwrap();
        assert!((parsed - 0.5).abs() < 1e-6); // Should still be 0.5 with linear easing
    }

    #[test]
    fn test_m_ease_100() {
        // Test with percentage scale (0-100) - defaults
        let result = render("{{ 50 | m_ease_100('ease_in_cubic') }}").unwrap();
        let parsed: f64 = result.trim().parse().unwrap();
        // Should produce a reasonable eased value between 0 and 100
        assert!(parsed > 0.0 && parsed < 100.0);
        // For 50% input with ease_in_cubic, should be less than 50 (easing in)
        assert!(parsed < 50.0);

        // Test with custom control points (same as ease_in_cubic)
        let result = render("{{ 50 | m_ease_100([0.55, 0.085, 0.68, 0.53]) }}").unwrap();
        let parsed: f64 = result.trim().parse().unwrap();
        assert!(parsed > 0.0 && parsed < 100.0);
        assert!(parsed < 50.0);

        // Test with custom min/max
        let result = render("{{ 50 | m_ease_100('ease_in_cubic', 20, 80) }}").unwrap();
        let parsed: f64 = result.trim().parse().unwrap();
        assert!(parsed > 20.0 && parsed < 80.0);
    }

    #[test]
    fn test_m_ease_1000() {
        // Test with permille scale (0-1000) - defaults
        let result = render("{{ 500 | m_ease_1000('ease_in_cubic') }}").unwrap();
        let parsed: f64 = result.trim().parse().unwrap();
        // Should produce a reasonable eased value between 0 and 1000
        assert!(parsed > 0.0 && parsed < 1000.0);
        // For 500/1000 = 50% input with ease_in_cubic, should be less than 500
        assert!(parsed < 500.0);

        // Test with custom control points (same as ease_in_cubic)
        let result = render("{{ 500 | m_ease_1000([0.55, 0.085, 0.68, 0.53]) }}").unwrap();
        let parsed: f64 = result.trim().parse().unwrap();
        assert!(parsed > 0.0 && parsed < 1000.0);
        assert!(parsed < 500.0);

        // Test with custom min/max
        let result = render("{{ 500 | m_ease_1000('ease_in_cubic', 200, 800) }}").unwrap();
        let parsed: f64 = result.trim().parse().unwrap();
        assert!(parsed > 200.0 && parsed < 800.0);
    }
}
