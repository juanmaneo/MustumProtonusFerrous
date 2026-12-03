//! Exception rows captured from Wine's `stubprobe.exe` and `xpsprint/ordinalprobe.exe`.

use mpf_xpsprint::{StubException, StubFunction};

pub(super) const ROWS: [StubFunction; 5] = [
    StubFunction::Name("StartXpsPrintJob1"),
    StubFunction::Name("StartXpsPrintJob"),
    StubFunction::Ordinal(3),
    StubFunction::Ordinal(5),
    StubFunction::Name("DllMain"),
];

pub(super) fn expected(function: StubFunction) -> StubException {
    StubException {
        code: 0x8000_0100,
        flags: 0x1,
        number_parameters: 2,
        module: "xpsprint.dll",
        function,
    }
}
