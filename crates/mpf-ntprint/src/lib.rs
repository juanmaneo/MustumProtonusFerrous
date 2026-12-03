//! Headless subset of Wine's `dlls/ntprint/ntprint.c` monitor enumeration.
//!
//! The C file has three exports. Its monitor-info create/destroy exports manage
//! a snapshot obtained from the spooler, while `PSetupEnumMonitor` enumerates
//! that snapshot by index. This crate models the snapshot with owned names and
//! ports the enumeration rules without depending on the spooler.
//!
//! Ported (partial):
//! - `PSetupCreateMonitorInfo` / `PSetupDestroyMonitorInfo`: [`MonitorInfo`]
//!   owns a snapshot of monitor names and releases it through normal Rust drop.
//!   `MonitorInfo::from_names` takes the place of Wine's spooler-backed
//!   `EnumMonitorsW` acquisition; it does not contact a print server.
//! - `PSetupEnumMonitor`: [`MonitorInfo::enum_monitor_name_call`] and
//!   [`enum_monitor_name`]. Given an index and a buffer capacity in WCHARs,
//!   enumeration returns the name plus its NUL, the required size, or "no more
//!   items". The richer call reports Wine's resulting `*psize`: unchanged on
//!   success or "no more items", and changed to the required length when the
//!   buffer is too small. The write into `buffer` is represented by a `Vec`.
//!   Divergence: Wine's `lstrlenW` reads past a name that has no NUL, which is
//!   undefined behaviour here. A name without a NUL ends at its slice end.
//!   Wine also crashes on a NULL `psize` or `buffer`; the port takes neither.
//!
//! Skipped (32 `ntprint.spec` stubs, plus the spooler-backed portion of
//! `PSetupCreateMonitorInfo`):
//! - Wine's create export calls `EnumMonitorsW` on a print server to obtain the
//!   snapshot. This crate requires names to be supplied by the caller instead.
//! - 32 `stub` entries (for example `PSetupInstallMonitor`, `PSetupGetDriverInfo3`,
//!   `PSetupSelectDriver`): spec-only names with no body in `ntprint.c`. They
//!   cover driver, monitor and ICM installation, printer device lists, driver
//!   dialogs and INF search. Porting them would invent behaviour.

/// An owned snapshot of monitor names, analogous to Wine's monitor-info handle.
///
/// Wine fills this snapshot by querying the spooler in `PSetupCreateMonitorInfo`.
/// This safe, headless model instead takes the names as input; dropping the value
/// releases its owned snapshot, like `PSetupDestroyMonitorInfo`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorInfo {
    names: Vec<Vec<u16>>,
}

impl MonitorInfo {
    /// Creates a monitor-info snapshot from owned UTF-16 monitor names.
    ///
    /// Names may include a trailing NUL; enumeration stops at the first NUL, as
    /// Wine's `lstrlenW` does. Names without a NUL end at the end of their slice.
    pub fn from_names(names: impl IntoIterator<Item = Vec<u16>>) -> Self {
        Self {
            names: names.into_iter().collect(),
        }
    }

    /// Returns the number of monitor names in this snapshot.
    pub fn len(&self) -> usize {
        self.names.len()
    }

    /// Returns whether this snapshot contains no monitors.
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// Enumerates one monitor by index, returning Wine's resulting `*psize` value.
    pub fn enum_monitor_name_call(
        &self,
        index: usize,
        capacity: usize,
    ) -> Result<EnumMonitorSuccess, EnumMonitorFailure> {
        enum_monitor_name_call_for(self.names.get(index).map(Vec::as_slice), capacity)
    }
}

/// `ERROR_INSUFFICIENT_BUFFER`, the last error Wine sets when the name does not fit.
pub const ERROR_INSUFFICIENT_BUFFER: u32 = 122;

/// `ERROR_NO_MORE_ITEMS`, the last error Wine sets when the index is past the last monitor.
pub const ERROR_NO_MORE_ITEMS: u32 = 259;

/// Why `enum_monitor_name` did not copy a name.
#[derive(Debug, PartialEq, Eq)]
pub enum EnumMonitorError {
    /// The name and its NUL need `needed` WCHARs, which Wine stores in `*psize`.
    InsufficientBuffer { needed: usize },
    /// `index` is not below the number of monitors.
    NoMoreItems,
}

impl EnumMonitorError {
    /// The Win32 error code that Wine leaves in `GetLastError`.
    pub fn win32_error(&self) -> u32 {
        match self {
            Self::InsufficientBuffer { .. } => ERROR_INSUFFICIENT_BUFFER,
            Self::NoMoreItems => ERROR_NO_MORE_ITEMS,
        }
    }
}

/// A successful `PSetupEnumMonitor`-style call.
#[derive(Debug, PartialEq, Eq)]
pub struct EnumMonitorSuccess {
    /// The monitor name copied to the caller's buffer, including its trailing NUL.
    pub copied: Vec<u16>,
    /// The resulting `*psize` value. Wine leaves it as the input capacity on success.
    pub size: usize,
}

/// A failed `PSetupEnumMonitor`-style call.
#[derive(Debug, PartialEq, Eq)]
pub struct EnumMonitorFailure {
    /// Why the call failed.
    pub error: EnumMonitorError,
    /// The resulting `*psize` value. Wine changes it only for `ERROR_INSUFFICIENT_BUFFER`.
    pub size: usize,
}

/// Models one `PSetupEnumMonitor` call, including Wine's `*psize` output rule.
///
/// The name is read up to its first NUL, as `lstrlenW` does. On success, Wine copies
/// `len + 1` WCHARs and leaves `*psize` unchanged. If the buffer is too small, Wine
/// stores `len + 1` in `*psize` and reports `ERROR_INSUFFICIENT_BUFFER`. If `index`
/// is out of range, Wine reports `ERROR_NO_MORE_ITEMS` without changing `*psize`.
pub fn enum_monitor_name_call(
    names: &[&[u16]],
    index: usize,
    capacity: usize,
) -> Result<EnumMonitorSuccess, EnumMonitorFailure> {
    enum_monitor_name_call_for(names.get(index).copied(), capacity)
}

fn enum_monitor_name_call_for(
    name: Option<&[u16]>,
    capacity: usize,
) -> Result<EnumMonitorSuccess, EnumMonitorFailure> {
    let Some(name) = name else {
        return Err(EnumMonitorFailure {
            error: EnumMonitorError::NoMoreItems,
            size: capacity,
        });
    };
    let len = name
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(name.len());
    let needed = len + 1;
    if needed > capacity {
        return Err(EnumMonitorFailure {
            error: EnumMonitorError::InsufficientBuffer { needed },
            size: needed,
        });
    }
    let mut copied = name[..len].to_vec();
    copied.push(0);
    Ok(EnumMonitorSuccess {
        copied,
        size: capacity,
    })
}

/// Returns the monitor name at `index` with its NUL terminator, as Wine's `PSetupEnumMonitor` copies it.
///
/// The name is read up to its first NUL, as `lstrlenW` does. The copy has `len + 1` units and is returned only when that count is at most `capacity`. Otherwise the error carries the count the caller must allocate.
pub fn enum_monitor_name(
    names: &[&[u16]],
    index: usize,
    capacity: usize,
) -> Result<Vec<u16>, EnumMonitorError> {
    enum_monitor_name_call(names, index, capacity)
        .map(|success| success.copied)
        .map_err(|failure| failure.error)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    fn run(names: &[&str], index: usize, capacity: usize) -> Result<Vec<u16>, EnumMonitorError> {
        let wide_names: Vec<Vec<u16>> = names.iter().map(|name| wide(name)).collect();
        let slices: Vec<&[u16]> = wide_names.iter().map(Vec::as_slice).collect();
        enum_monitor_name(&slices, index, capacity)
    }

    fn run_call(
        names: &[&str],
        index: usize,
        capacity: usize,
    ) -> Result<EnumMonitorSuccess, EnumMonitorFailure> {
        let wide_names: Vec<Vec<u16>> = names.iter().map(|name| wide(name)).collect();
        let slices: Vec<&[u16]> = wide_names.iter().map(Vec::as_slice).collect();
        enum_monitor_name_call(&slices, index, capacity)
    }

    /// What one `PSetupEnumMonitor` call did, as the oracle reports it.
    enum Outcome {
        /// The buffer received this text, with its trailing NUL.
        Copied(&'static str),
        /// `*psize` came back as this count.
        Insufficient(usize),
        NoMoreItems,
    }

    #[test]
    fn enum_monitor_matches_wine_oracle() {
        // Rows E01 to E20 of target/canon/ntprint/out_enum_monitor.txt, in input order.
        let cases: [(&str, &[&str], usize, usize, Outcome); 20] = [
    ("E01", &[], 0, 10, Outcome::NoMoreItems),
    ("E02", &["Local Port"], 0, 11, Outcome::Copied("Local Port\u{0}")),
    ("E03", &["Local Port"], 0, 10, Outcome::Insufficient(11)),
    ("E04", &["Local Port"], 0, 0, Outcome::Insufficient(11)),
    ("E05", &["Local Port"], 1, 100, Outcome::NoMoreItems),
    ("E06", &["Local Port"], 1, 0, Outcome::NoMoreItems),
    ("E07", &[""], 0, 1, Outcome::Copied("\u{0}")),
    ("E08", &[""], 0, 0, Outcome::Insufficient(1)),
    ("E09", &["A"], 0, 2, Outcome::Copied("A\u{0}")),
    ("E10", &["A"], 0, 1, Outcome::Insufficient(2)),
    ("E11", &["Local Port", "Standard TCP/IP Port", "USB Monitor"], 1, 100, Outcome::Copied("Standard TCP/IP Port\u{0}")),
    ("E12", &["Local Port", "Standard TCP/IP Port", "USB Monitor"], 2, 12, Outcome::Copied("USB Monitor\u{0}")),
    ("E13", &["Local Port", "Standard TCP/IP Port", "USB Monitor"], 1, 20, Outcome::Insufficient(21)),
    ("E14", &["Local Port", "Standard TCP/IP Port", "USB Monitor"], 0, 20, Outcome::Copied("Local Port\u{0}")),
    ("E15", &["Local Port", "Standard TCP/IP Port", "USB Monitor"], 3, 500, Outcome::NoMoreItems),
    ("E16", &["Local Port", "Standard TCP/IP Port", "USB Monitor"], 99, 0, Outcome::NoMoreItems),
    ("E17", &["ab\u{0}cd"], 0, 10, Outcome::Copied("ab\u{0}")),
    ("E18", &["Ünïcode Mon"], 0, 12, Outcome::Copied("Ünïcode Mon\u{0}")),
    ("E19", &["emoji 😀 port"], 0, 13, Outcome::Insufficient(14)),
    ("E20", &["WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW"], 0, 260, Outcome::Copied("WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW\u{0}")),
        ];
        for (id, names, index, capacity, want) in cases {
            let got = run(names, index, capacity);
            match want {
                Outcome::Copied(text) => assert_eq!(got, Ok(wide(text)), "{id}"),
                Outcome::Insufficient(needed) => assert_eq!(
                    got,
                    Err(EnumMonitorError::InsufficientBuffer { needed }),
                    "{id}"
                ),
                Outcome::NoMoreItems => assert_eq!(got, Err(EnumMonitorError::NoMoreItems), "{id}"),
            }
        }
    }

    #[test]
    fn index_is_checked_before_capacity() {
        assert_eq!(run(&[], 0, 0), Err(EnumMonitorError::NoMoreItems));
        assert_eq!(run(&["A"], 1, 0), Err(EnumMonitorError::NoMoreItems));
        assert_eq!(
            run(&["A"], usize::MAX, 0),
            Err(EnumMonitorError::NoMoreItems)
        );
    }

    #[test]
    fn call_reports_wine_psize_mutation_rules() {
        assert_eq!(
            run_call(&["Local Port"], 0, 12),
            Ok(EnumMonitorSuccess {
                copied: wide("Local Port\0"),
                size: 12,
            })
        );
        assert_eq!(
            run_call(&["Local Port"], 0, 10),
            Err(EnumMonitorFailure {
                error: EnumMonitorError::InsufficientBuffer { needed: 11 },
                size: 11,
            })
        );
        assert_eq!(
            run_call(&["Local Port"], 1, 123),
            Err(EnumMonitorFailure {
                error: EnumMonitorError::NoMoreItems,
                size: 123,
            })
        );
    }

    #[test]
    fn every_capacity_boundary_for_one_name() {
        for capacity in 0..=12 {
            let want = if capacity >= 11 {
                Ok(wide("Local Port\0"))
            } else {
                Err(EnumMonitorError::InsufficientBuffer { needed: 11 })
            };
            assert_eq!(
                run(&["Local Port"], 0, capacity),
                want,
                "capacity {capacity}"
            );
        }
    }

    #[test]
    fn leading_nul_gives_an_empty_name() {
        assert_eq!(run(&["\0abc"], 0, 1), Ok(vec![0]));
        assert_eq!(
            run(&["\0abc"], 0, 0),
            Err(EnumMonitorError::InsufficientBuffer { needed: 1 })
        );
    }

    #[test]
    fn name_without_nul_ends_at_the_slice_end() {
        let units = [u16::from(b'A'), u16::from(b'B')];
        assert_eq!(enum_monitor_name(&[&units], 0, 3), Ok(vec![65, 66, 0]));
        assert_eq!(
            enum_monitor_name(&[&units], 0, 2),
            Err(EnumMonitorError::InsufficientBuffer { needed: 3 })
        );
    }

    #[test]
    fn empty_monitor_list_has_no_items() {
        assert_eq!(
            enum_monitor_name(&[], 0, usize::MAX),
            Err(EnumMonitorError::NoMoreItems)
        );
    }

    #[test]
    fn errors_carry_the_wine_last_error_codes() {
        assert_eq!(ERROR_INSUFFICIENT_BUFFER, 122);
        assert_eq!(ERROR_NO_MORE_ITEMS, 259);
        assert_eq!(
            EnumMonitorError::InsufficientBuffer { needed: 5 }.win32_error(),
            122
        );
        assert_eq!(EnumMonitorError::NoMoreItems.win32_error(), 259);
    }

    #[test]
    fn errors_are_comparable_and_debug_printable() {
        let error = EnumMonitorError::InsufficientBuffer { needed: 7 };
        assert_eq!(error, EnumMonitorError::InsufficientBuffer { needed: 7 });
        assert_ne!(error, EnumMonitorError::NoMoreItems);
        assert_eq!(format!("{error:?}"), "InsufficientBuffer { needed: 7 }");
        assert_eq!(
            format!("{:?}", EnumMonitorError::NoMoreItems),
            "NoMoreItems"
        );
    }
}
