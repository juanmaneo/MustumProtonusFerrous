//! Port of the state and stub behavior of `D3DPERF_*` in Wine `dlls/d3d9/d3d9_main.c`.

/// Event nesting depth shared by `D3DPERF_BeginEvent` and `D3DPERF_EndEvent`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PerfState {
    level: i32,
}

impl PerfState {
    /// Returns the depth before the increment, as `D3DPERF_BeginEvent` does.
    pub fn begin_event(&mut self) -> i32 {
        let previous = self.level;
        self.level = self.level.wrapping_add(1);
        previous
    }

    /// Returns the depth after the decrement, as `D3DPERF_EndEvent` does.
    pub fn end_event(&mut self) -> i32 {
        self.level = self.level.wrapping_sub(1);
        self.level
    }

    /// Mirrors the `D3DPERF_GetStatus` stub, which always reports 0.
    pub fn status(&self) -> u32 {
        0
    }

    /// Mirrors the `D3DPERF_QueryRepeatFrame` stub, which always reports FALSE.
    pub fn query_repeat_frame(&self) -> bool {
        false
    }
}
