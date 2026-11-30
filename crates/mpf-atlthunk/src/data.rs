/// The per-thunk target procedure and argument stored by Wine's `AtlThunkData_t`.
///
/// Addresses use `u64` to match the address representation used by this crate's
/// architecture-independent thunk encoders.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ThunkData {
    pub proc_: u64,
    pub arg: u64,
}

impl ThunkData {
    /// Mirrors `AtlThunk_InitData`: replace the thunk's procedure and argument.
    pub fn init_data(&mut self, proc_: u64, arg: u64) {
        self.proc_ = proc_;
        self.arg = arg;
    }

    /// Returns the configured argument in place of the caller's first argument,
    /// as the thunk code created by `alloc_thunk_pool` and exposed by
    /// `AtlThunk_DataToCode` does.
    pub fn forward_first_argument(&self, _original: u64) -> u64 {
        self.arg
    }
}

#[cfg(test)]
mod tests {
    use super::ThunkData;

    #[test]
    fn init_data_stores_procedure_and_argument() {
        let mut data = ThunkData::default();

        data.init_data(0x1234_5678_9abc_def0, 0xfedc_ba98_7654_3210);

        assert_eq!(data.proc_, 0x1234_5678_9abc_def0);
        assert_eq!(data.arg, 0xfedc_ba98_7654_3210);
    }

    #[test]
    fn thunk_replaces_the_callers_first_argument() {
        let data = ThunkData {
            proc_: 0x9876,
            arg: 0x1234,
        };

        assert_eq!(data.forward_first_argument(0xdead), 0x1234);
    }

    #[test]
    fn init_data_replaces_previous_values() {
        let mut data = ThunkData {
            proc_: 0x1111,
            arg: 0x2222,
        };

        data.init_data(0, 0);

        assert_eq!(data, ThunkData::default());
    }
}
