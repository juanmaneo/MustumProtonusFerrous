//! `corewindow.c` static entry point.
use crate::Inspectable;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CoreWindowStatic;
impl Inspectable for CoreWindowStatic {}
impl CoreWindowStatic {
    /// `S_OK` with NULL; no CoreWindow instance is created.
    pub fn get_for_current_thread(&self) -> Option<()> {
        None
    }
}
