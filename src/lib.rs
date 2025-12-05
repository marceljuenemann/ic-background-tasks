//! # ic-threads
//!
//! A Rust library crate.







/// Returns a greeting message.
///
/// # Examples
///
/// ```
/// use ic_threads::greet;
///
/// let message = greet("World");
/// assert_eq!(message, "Hello, World!");
/// ```
pub fn greet(name: &str) -> String {
    format!("Hello, {}!", name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_greet() {
        assert_eq!(greet("Rust"), "Hello, Rust!");
    }
}
