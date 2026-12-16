use minijinja::{Environment, Value};

// iif function: if truthy, return truth_any, else false_any
fn iif_function(args: &[Value]) -> Result<Value, minijinja::Error> {
    if args.len() != 3 {
        return Err(minijinja::Error::new(
            minijinja::ErrorKind::InvalidOperation,
            "iif() takes exactly three arguments: truthy, truth_any, false_any",
        ));
    }
    let truthy = &args[0];
    let truth_any = &args[1];
    let false_any = &args[2];

    if truthy.is_true() {
        Ok(truth_any.clone())
    } else {
        Ok(false_any.clone())
    }
}

pub fn register_filters(env: &mut Environment<'_>) {
    register_filter_and_function!(env, "iif", iif_function);
}
