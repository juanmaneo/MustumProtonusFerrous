//! Build-contract subset of Wine's `dlls/tzres`; timezone resources are compiled from a resource script.
pub const MODULE: &str = "tzres.dll";
pub const RESOURCE_SOURCE: &str = "tzres.rc";
pub const BUILD_INPUTS: usize = 1;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "tzres.dll");
        assert_eq!(RESOURCE_SOURCE, "tzres.rc");
        assert_eq!(BUILD_INPUTS, 1);
    }
}
