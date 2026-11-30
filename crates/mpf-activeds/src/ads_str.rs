//! Portable form of `ReallocADsStr`: the target string is replaced by a copy of the value.
//!
//! The reference is a stub, so this follows the documented ActiveDS contract. Allocation
//! failures are not modeled, so the operation always succeeds.

/// Replaces the contents of `target` with a copy of `value`, as `ReallocADsStr` does.
pub fn realloc_ads_str(target: &mut String, value: &str) {
    target.clear();
    target.push_str(value);
}

#[cfg(test)]
mod tests {
    use super::realloc_ads_str;

    #[test]
    fn replaces_the_previous_string() {
        let mut target = "old value".to_owned();

        realloc_ads_str(&mut target, "new");

        assert_eq!(target, "new");
    }

    #[test]
    fn empty_value_clears_the_target() {
        let mut target = "old value".to_owned();

        realloc_ads_str(&mut target, "");

        assert_eq!(target, "");
    }
}
