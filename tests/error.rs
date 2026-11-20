

// A helper function that forces the compiler to check trait bounds
fn assert_trait_bounds<T: core::fmt::Debug + core::fmt::Display + core::error::Error>() {}

#[test]
fn serde_sbe_error_should_implement_core_traits() {
    assert_trait_bounds::<serde_sbe::Error>();
}
