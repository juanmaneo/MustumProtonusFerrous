//! Build-contract subset of Wine `dlls/d3d9`; runtime behavior is not reimplemented.
pub const MODULE: &str = "d3d9.dll";
pub const IMPORTS: &str = "dxguid uuid wined3d";
pub const EXPORT_DECLARATIONS: usize = 15;
pub const STUB_DECLARATIONS: usize = 3;
pub const BUILD_INPUTS: usize = 12;
pub mod perf;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "d3d9.dll");
        assert_eq!(IMPORTS, "dxguid uuid wined3d");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (15, 3, 12)
        );
    }

    #[test]
    fn perf_begin_event_returns_previous_depth() {
        let mut perf = perf::PerfState::default();
        assert_eq!(perf.begin_event(), 0);
        assert_eq!(perf.begin_event(), 1);
        assert_eq!(perf.begin_event(), 2);
    }

    #[test]
    fn perf_end_event_returns_new_depth() {
        let mut perf = perf::PerfState::default();
        perf.begin_event();
        perf.begin_event();
        assert_eq!(perf.end_event(), 1);
        assert_eq!(perf.end_event(), 0);
        assert_eq!(perf.end_event(), -1);
    }

    #[test]
    fn perf_depth_tracks_unbalanced_calls() {
        let mut perf = perf::PerfState::default();
        assert_eq!(perf.end_event(), -1);
        assert_eq!(perf.begin_event(), -1);
        assert_eq!(perf.end_event(), -1);
    }

    #[test]
    fn perf_stubs_report_fixed_values() {
        let perf = perf::PerfState::default();
        assert_eq!(perf.status(), 0);
        assert!(!perf.query_repeat_frame());
    }
}
