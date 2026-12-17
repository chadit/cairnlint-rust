// Stands in for argh, whose `FromArgValue` trait fixes the error type to
// `String`, so the trait comes from another crate as it does in a real build.

pub trait FromArgValue: Sized {
    fn from_arg_value(value: &str) -> Result<Self, String>;
}
