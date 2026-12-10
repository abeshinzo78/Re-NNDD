pub mod html;
pub mod json;
pub mod time;

macro_rules! static_regex {
    ($name:ident, $pattern:expr) => {
        fn $name() -> &'static ::regex::Regex {
            #[allow(clippy::expect_used)]
            fn build() -> ::regex::Regex {
                ::regex::Regex::new($pattern).expect("static regex compiles")
            }
            static RE: ::std::sync::OnceLock<::regex::Regex> = ::std::sync::OnceLock::new();
            RE.get_or_init(build)
        }
    };
}

pub(crate) use static_regex;
