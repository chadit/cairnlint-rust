// Stands in for argh, whose `FromArgValue` trait fixes the error type to
// `String`, so the trait comes from another crate as it does in a real build.

pub trait FromArgValue: Sized {
    fn from_arg_value(value: &str) -> Result<Self, String>;
}

pub trait NormalizeArg {
    type Err;

    fn normalize(value: &str) -> Result<String, Self::Err>;
}

pub trait ParsePort {
    const PARSE: fn(&str) -> Result<u16, String>;

    fn parse_optional(value: &str) -> Option<Result<u16, String>>;
}
