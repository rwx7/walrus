use crate::color::hct;
use mcu_material_color::hct::Hct;
use minijinja::{Error as MjError, Value};

pub fn to_f64(name: &str, value: Option<&Value>) -> Result<f64, MjError> {
    // convert or return error
    value
        .and_then(|v| f64::try_from(v.clone()).ok())
        .ok_or_else(|| {
            MjError::new(
                minijinja::ErrorKind::InvalidOperation,
                format!("arg {}: expected a number", name),
            )
        })
}

pub fn value_to_hct(v: &Value) -> Option<Hct> {
    // Try u32 ARGB integer
    if let Some(u) = v.as_i64() {
        return Some(Hct::from_int(u as u32));
    }

    // Fall back to string parsing
    if let Some(s) = v.as_str() {
        return hct::parse_color(s);
    }

    None
}

pub fn hct_to_value(c: Hct) -> Value {
    Value::from(c.to_int())
}

pub fn to_vec_f64(name: &str, value: Option<&Value>) -> Result<Vec<f64>, MjError> {
    if let Some(v) = value {
        let vec: Vec<f64> = v
            .try_iter()
            .ok()
            .and_then(|iter| {
                iter.map(|v| f64::try_from(v).ok())
                    .collect::<Option<Vec<f64>>>()
            })
            .ok_or_else(|| {
                MjError::new(
                    minijinja::ErrorKind::InvalidOperation,
                    format!("arg {}: expected an array of numbers", name),
                )
            })?;

        return Ok(vec);
    }

    // Provided value is not an array
    Err(MjError::new(
        minijinja::ErrorKind::InvalidOperation,
        format!("arg {}: expected an array", name),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_to_vec_f64_from_array() {
        let v = Value::from(vec![Value::from(1.5), Value::from(2.25), Value::from(3.0)]);
        let r = to_vec_f64("test", Some(&v)).expect("should parse array");
        assert_eq!(r, vec![1.5, 2.25, 3.0]);
    }

    #[test]
    fn test_to_vec_f64_empty_returns_default() {
        let v = Value::from(vec![] as Vec<Value>);
        let r = to_vec_f64("test", Some(&v)).expect("should parse array");
        assert_eq!(r, vec![] as Vec<f64>);
    }

    #[test]
    fn test_to_vec_f64_none_returns_empty() {
        let err = to_vec_f64("test", None).unwrap_err();
        assert_eq!(err.kind(), minijinja::ErrorKind::InvalidOperation);
    }

    #[test]
    fn test_to_vec_f64_error_on_non_numeric_element() {
        let v = Value::from(vec![Value::from(1), Value::from("x")]);
        let err = to_vec_f64("test", Some(&v)).unwrap_err();
        // expect an invalid operation error
        assert_eq!(err.kind(), minijinja::ErrorKind::InvalidOperation);
    }
}
