macro_rules! register_filter_and_function {
    ($env:expr, $name:expr, $func:expr) => {
        $env.add_function($name, $func);
        $env.add_filter(
            $name,
            |value: Value, args: &[Value]| -> Result<Value, minijinja::Error> {
                let mut all_args = vec![value];
                all_args.extend_from_slice(args);
                $func(&all_args)
            },
        );
    };
}

pub mod context_filters;
mod convert;
pub mod hct_filters;
pub mod lang_filters;
pub mod math_filters;
pub mod os_filters;
pub mod string_filters;
pub mod template;
