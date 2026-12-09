//! Conformance tests for `mpf_ntdll::unwind`, seeded from the x86-64 cases of
//! Wine `dlls/ntdll/tests/unwind.c` (`test_virtual_unwind_x86`).
//!
//! Each Wine case places a function and its `UNWIND_INFO` blob in a 4 KiB image.
//! The blobs are written byte by byte, as in the C source. The stack is a window
//! of 256 words where word `j` holds `j * 8`, so a stack value equals its byte
//! offset from the stack base. Expected rows therefore give the offset, and the
//! tests compare raw values.
//!
//! Skipped Wine cases and why:
//! - `test_dynamic_unwind` and `RtlInstallFunctionTableCallback`: they need the
//!   live process and its callbacks.
//! - ARM and ARM64 unwinding: they need their own CPU context and unwind format.
//! - `function_5`: it sits under `#if 0` in the C source.
//! - `RtlVirtualUnwind`, `RtlLookupFunctionEntry` and the NHANDLER/EHANDLER
//!   pointer variants: they are wrappers over the same single unwinding step.
//! - `__C_specific_handler`: it belongs to exception dispatch.
//! - Every `broken_results_*` table: they record known Wine bugs.
//! - Row 0x28 of the chained-function table case: Wine omits it.

use mpf_ntdll::ntstatus::{
    STATUS_ACCESS_VIOLATION, STATUS_BAD_FUNCTION_TABLE, STATUS_INVALID_PARAMETER,
};
use mpf_ntdll::unwind::{
    virtual_unwind, FunctionTable, Memory, RuntimeFunction, UnwindCode, UnwindError, UnwindInfo,
    UnwindOp, VirtualUnwind, UNW_FLAG_CHAININFO, UNW_FLAG_EHANDLER, UNW_FLAG_NHANDLER,
    UNW_FLAG_UHANDLER,
};

const IMAGE_BASE: u64 = 0x1_4000_0000;
const STACK_BASE: u64 = 0x2000_0000;
const IMAGE_SIZE: usize = 4096;
const CODE_OFFSET: u32 = 1024;
const UNWIND_OFFSET: u32 = 2048;
const HANDLER_RVA: u32 = 0x200;

const RBX: u8 = 3;
const RSP: u8 = 4;
const RBP: u8 = 5;
const RSI: u8 = 6;
const RDI: u8 = 7;
const R12: u8 = 12;

/// One expected row of a Wine result table. `offset` is the instruction offset
/// from the function start. `regs` lists the restored registers. A value `v`
/// means "the stack word at byte offset `v`", and a negative `rsp` value `-v`
/// means the absolute value `v`, as in the machine-frame rows.
struct Row {
    offset: u32,
    handler: bool,
    rip: u64,
    frame: u64,
    regs: &'static [(u8, i64)],
}

const fn row(offset: u32, handler: bool, rip: u64, frame: u64, regs: &'static [(u8, i64)]) -> Row {
    Row {
        offset,
        handler,
        rip,
        frame,
        regs,
    }
}

const FUNCTION_0: &[u8] = &[
    0x57, 0xff, 0xf5, 0x48, 0x81, 0xec, 0x10, 0x01, 0x00, 0x00, 0x48, 0x8d, 0x6c, 0x24, 0x30, 0x48,
    0x89, 0x9d, 0xf0, 0x00, 0x00, 0x00, 0x48, 0x89, 0xb5, 0xf8, 0x00, 0x00, 0x00, 0x90, 0x48, 0x8b,
    0x9d, 0xf0, 0x00, 0x00, 0x00, 0x48, 0x8b, 0xb5, 0xf8, 0x00, 0x00, 0x00, 0x48, 0x8d, 0xa5, 0xe0,
    0x00, 0x00, 0x00, 0x5d, 0x5f, 0xc3,
];

const UNWIND_INFO_0: &[u8] = &[
    0x09, 0x1d, 0x09, 0x35, 0x1d, 0x64, 0x25, 0x00, 0x16, 0x34, 0x24, 0x00, 0x0f, 0x53, 0x0a, 0x01,
    0x22, 0x00, 0x03, 0x50, 0x01, 0x70, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x05, 0x06, 0x07, 0x08,
];

const FUNCTION_1: &[u8] = &[
    0x53, 0x55, 0x56, 0x57, 0x41, 0x54, 0x48, 0x83, 0xec, 0x30, 0x90, 0x90, 0x48, 0x83, 0xc4, 0x30,
    0x41, 0x5c, 0x5f, 0x5e, 0x5d, 0x5b, 0xc3,
];

const UNWIND_INFO_1: &[u8] = &[
    0x09, 0x0a, 0x06, 0x00, 0x0a, 0x52, 0x06, 0xc0, 0x04, 0x70, 0x03, 0x60, 0x02, 0x50, 0x01, 0x30,
    0x00, 0x02, 0x00, 0x00, 0x05, 0x06, 0x07, 0x08,
];

const FUNCTION_2: &[u8] = &[0x55, 0x90, 0x90, 0x5d, 0xc3];

const UNWIND_INFO_2: &[u8] = &[
    0x09, 0x00, 0x02, 0x00, 0x01, 0x50, 0x00, 0x0a, 0x00, 0x02, 0x00, 0x00, 0x05, 0x06, 0x07, 0x08,
];

const UNWIND_INFO_3: &[u8] = &[
    0x09, 0x00, 0x02, 0x00, 0x01, 0x50, 0x00, 0x1a, 0x00, 0x02, 0x00, 0x00, 0x05, 0x06, 0x07, 0x08,
];

const FUNCTION_4: &[u8] = &[0x55, 0x5d, 0xc3];

const UNWIND_INFO_4: &[u8] = &[
    0x09, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x05, 0x06, 0x07, 0x08,
];

const FUNCTION_6_1: &[u8] = &[0x55, 0x90, 0x5d, 0xeb, 0x02, 0x90, 0xc3];

const FUNCTION_6_2: &[u8] = &[0x55, 0x90, 0x5d, 0xeb, 0x01, 0x90, 0xc3];

const FUNCTION_6_3: &[u8] = &[0x55, 0x90, 0x5d, 0xe9, 0x55, 0x55, 0x55, 0x55, 0x90, 0xc3];

/// `UNWIND_INFO` with one `PUSH rbp` and no handler. The lea-epilog test reuses it.
const UNWIND_INFO_6: &[u8] = &[
    0x01, 0x01, 0x01, 0x00, 0x01, 0x50, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

const FUNCTION_LEA_EPILOG: &[u8] = &[0x55, 0x48, 0x8d, 0x65, 0xf0, 0x5d, 0xc3];

const FUNCTION_7: &[u8] = &[
    // Outer part: `sub`, `mov`, `jmp` into the chained part, `mov`, `add`, `ret`.
    0x48, 0x83, 0xec, 0x30, 0x48, 0x89, 0x5c, 0x24, 0x10, 0x90, 0xe9, 0x0b, 0x00, 0x00, 0x00, 0x90,
    0x48, 0x8b, 0x5c, 0x24, 0x10, 0x48, 0x83, 0xc4, 0x30, 0xc3,
    // Chained part, starting at offset 0x1a: `push`, `sub`, `lea`, `mov`, two jumps, `mov`,
    // `add`, `pop`, `ret`.
    0x55, 0x48, 0x83, 0xec, 0x50, 0x48, 0x8d, 0x6c, 0x24, 0x30, 0x48, 0x89, 0x5d, 0x10, 0xe9, 0xe3,
    0xff, 0xff, 0xff, 0xe9, 0x00, 0x00, 0x00, 0x00, 0x90, 0x48, 0x8b, 0x5d, 0x10, 0x48, 0x83, 0xc4,
    0x50, 0x5d, 0xc3,
];

/// Outer `UNWIND_INFO` with `UNW_FLAG_CHAININFO`. Its chained `RUNTIME_FUNCTION`
/// at offset 16 is already rewritten to `{1024, 1050, 2076}`, as the C harness
/// does. The chained info at offset 28 describes the first part of the function.
const UNWIND_INFO_7: &[u8] = &[
    0x21, 0x0e, 0x05, 0x35, 0x0e, 0x34, 0x02, 0x00, 0x0f, 0x53, 0x05, 0x52, 0x01, 0x50, 0x00, 0x00,
    0x00, 0x04, 0x00, 0x00, 0x1a, 0x04, 0x00, 0x00, 0x1c, 0x08, 0x00, 0x00, 0x01, 0x09, 0x03, 0x00,
    0x09, 0x34, 0x02, 0x00, 0x04, 0x52, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

const UNSUPPORTED_VERSION_INFO: &[u8] = &[0x03, 0x00, 0x00, 0x00];

const CODES_BLOB: &[u8] = &[
    // Header: version 1, no prolog, 22 slots, no frame register.
    0x01, 0x00, 0x16, 0x00, //
    0x01, 0x50, // PUSH_NONVOL rbp
    0x02, 0x22, // ALLOC_SMALL 24
    0x03, 0x01, 0x22, 0x00, // ALLOC_LARGE 0x110 (info 0)
    0x05, 0x11, 0x00, 0x01, 0x00, 0x00, // ALLOC_LARGE 256 (info 1)
    0x0a, 0x03, // SET_FPREG
    0x0b, 0x34, 0x02, 0x00, // SAVE_NONVOL rbx at 16
    0x0d, 0x65, 0x00, 0x01, 0x00, 0x00, // SAVE_NONVOL_FAR rsi at 256
    0x10, 0x68, 0x03, 0x00, // SAVE_XMM128 xmm6 at 48
    0x12, 0x79, 0x00, 0x02, 0x00, 0x00, // SAVE_XMM128_FAR xmm7 at 512
    0x15, 0x06, 0x00, 0x00, // EPILOG
    0x18, 0x1a, // PUSH_MACHFRAME with error code
    0x19, 0x07, // unknown code 7
];

/// Results for `function_0`. The frame is `rbp` (0x40) minus `0x30`, as set up by
/// the `lea` in the prolog.
const RESULTS_0: &[Row] = &[
    row(0x00, false, 0x000, 0x000, &[(RSP, 0x008)]),
    row(0x01, false, 0x008, 0x000, &[(RSP, 0x010), (RDI, 0x000)]),
    row(
        0x03,
        false,
        0x010,
        0x000,
        &[(RSP, 0x018), (RDI, 0x008), (RBP, 0x000)],
    ),
    row(
        0x0a,
        false,
        0x120,
        0x000,
        &[(RSP, 0x128), (RDI, 0x118), (RBP, 0x110)],
    ),
    row(
        0x0f,
        false,
        0x130,
        0x010,
        &[(RSP, 0x138), (RDI, 0x128), (RBP, 0x120)],
    ),
    row(
        0x16,
        false,
        0x130,
        0x010,
        &[(RSP, 0x138), (RDI, 0x128), (RBP, 0x120), (RBX, 0x130)],
    ),
    row(
        0x1d,
        true,
        0x130,
        0x010,
        &[
            (RSP, 0x138),
            (RDI, 0x128),
            (RBP, 0x120),
            (RBX, 0x130),
            (RSI, 0x138),
        ],
    ),
    row(
        0x1e,
        true,
        0x130,
        0x010,
        &[
            (RSP, 0x138),
            (RDI, 0x128),
            (RBP, 0x120),
            (RBX, 0x130),
            (RSI, 0x138),
        ],
    ),
    row(
        0x25,
        true,
        0x130,
        0x010,
        &[
            (RSP, 0x138),
            (RDI, 0x128),
            (RBP, 0x120),
            (RBX, 0x130),
            (RSI, 0x138),
        ],
    ),
    row(
        0x2c,
        false,
        0x130,
        0x130,
        &[(RSP, 0x138), (RDI, 0x128), (RBP, 0x120)],
    ),
    row(
        0x33,
        false,
        0x010,
        0x010,
        &[(RSP, 0x018), (RDI, 0x008), (RBP, 0x000)],
    ),
    row(0x34, false, 0x008, 0x008, &[(RSP, 0x010), (RDI, 0x000)]),
    row(0x35, false, 0x000, 0x000, &[(RSP, 0x008)]),
];

/// Results for `function_1`, which has only pushes and one `sub`.
const RESULTS_1: &[Row] = &[
    row(0x00, false, 0x000, 0x000, &[(RSP, 0x008)]),
    row(0x01, false, 0x008, 0x000, &[(RSP, 0x010), (RBX, 0x000)]),
    row(
        0x02,
        false,
        0x010,
        0x000,
        &[(RSP, 0x018), (RBX, 0x008), (RBP, 0x000)],
    ),
    row(
        0x03,
        false,
        0x018,
        0x000,
        &[(RSP, 0x020), (RBX, 0x010), (RBP, 0x008), (RSI, 0x000)],
    ),
    row(
        0x04,
        false,
        0x020,
        0x000,
        &[
            (RSP, 0x028),
            (RBX, 0x018),
            (RBP, 0x010),
            (RSI, 0x008),
            (RDI, 0x000),
        ],
    ),
    row(
        0x06,
        false,
        0x028,
        0x000,
        &[
            (RSP, 0x030),
            (RBX, 0x020),
            (RBP, 0x018),
            (RSI, 0x010),
            (RDI, 0x008),
            (R12, 0x000),
        ],
    ),
    row(
        0x0a,
        true,
        0x058,
        0x000,
        &[
            (RSP, 0x060),
            (RBX, 0x050),
            (RBP, 0x048),
            (RSI, 0x040),
            (RDI, 0x038),
            (R12, 0x030),
        ],
    ),
    row(
        0x0c,
        false,
        0x058,
        0x000,
        &[
            (RSP, 0x060),
            (RBX, 0x050),
            (RBP, 0x048),
            (RSI, 0x040),
            (RDI, 0x038),
            (R12, 0x030),
        ],
    ),
    row(
        0x10,
        false,
        0x028,
        0x000,
        &[
            (RSP, 0x030),
            (RBX, 0x020),
            (RBP, 0x018),
            (RSI, 0x010),
            (RDI, 0x008),
            (R12, 0x000),
        ],
    ),
    row(
        0x12,
        false,
        0x020,
        0x000,
        &[
            (RSP, 0x028),
            (RBX, 0x018),
            (RBP, 0x010),
            (RSI, 0x008),
            (RDI, 0x000),
        ],
    ),
    row(
        0x13,
        false,
        0x018,
        0x000,
        &[(RSP, 0x020), (RBX, 0x010), (RBP, 0x008), (RSI, 0x000)],
    ),
    row(
        0x14,
        false,
        0x010,
        0x000,
        &[(RSP, 0x018), (RBX, 0x008), (RBP, 0x000)],
    ),
    row(0x15, false, 0x008, 0x000, &[(RSP, 0x010), (RBX, 0x000)]),
    row(0x16, false, 0x000, 0x000, &[(RSP, 0x008)]),
];

/// Results for `function_2`. The machine frame sets rsp to the absolute value
/// `0x20`, which the row writes as `-0x20`.
const RESULTS_2: &[Row] = &[row(
    0x01,
    true,
    0x008,
    0x000,
    &[(RSP, -0x020), (RBP, 0x000)],
)];

/// Results for `function_2` with an error code, where rsp becomes `0x28`.
const RESULTS_3: &[Row] = &[row(
    0x01,
    true,
    0x010,
    0x000,
    &[(RSP, -0x028), (RBP, 0x000)],
)];

const RESULTS_4: &[Row] = &[row(0x01, true, 0x000, 0x000, &[(RSP, 0x008)])];

/// Results for `function_6_1`, `function_6_3` and the tail jumps: the jump leaves
/// the function, so the unwind is an epilog.
const RESULTS_6_EPILOGUE: &[Row] = &[
    row(0x00, false, 0x000, 0x000, &[(RSP, 0x008)]),
    row(0x01, false, 0x008, 0x000, &[(RSP, 0x010), (RBP, 0x000)]),
    row(0x02, false, 0x008, 0x000, &[(RSP, 0x010), (RBP, 0x000)]),
    row(0x03, false, 0x000, 0x000, &[(RSP, 0x008)]),
];

/// Results for `function_6_2` and the tail jumps into the same function: the jump
/// lands inside the function, so the unwind is a body.
const RESULTS_6_BODY: &[Row] = &[
    row(0x00, false, 0x000, 0x000, &[(RSP, 0x008)]),
    row(0x01, false, 0x008, 0x000, &[(RSP, 0x010), (RBP, 0x000)]),
    row(0x02, false, 0x008, 0x000, &[(RSP, 0x010), (RBP, 0x000)]),
    row(0x03, false, 0x008, 0x000, &[(RSP, 0x010), (RBP, 0x000)]),
];

/// Results for `function_7` with the full chain. Row 0x28 jumps to an address
/// outside the function, and the table is empty, so it is an epilog.
const RESULTS_7: &[Row] = &[
    row(0x1a, false, 0x030, 0x000, &[(RSP, 0x038), (RBX, 0x010)]),
    row(
        0x1b,
        false,
        0x038,
        0x000,
        &[(RSP, 0x040), (RBX, 0x010), (RBP, 0x000)],
    ),
    row(
        0x1f,
        false,
        0x068,
        0x000,
        &[(RSP, 0x070), (RBX, 0x010), (RBP, 0x030)],
    ),
    row(
        0x24,
        false,
        0x068,
        0x000,
        &[(RSP, 0x070), (RBX, 0x010), (RBP, 0x030)],
    ),
    row(0x28, false, 0x000, 0x000, &[(RSP, 0x008)]),
    row(
        0x2d,
        false,
        0x068,
        0x000,
        &[(RSP, 0x070), (RBX, 0x010), (RBP, 0x030)],
    ),
    row(
        0x32,
        false,
        0x068,
        0x000,
        &[(RSP, 0x070), (RBX, 0x010), (RBP, 0x030)],
    ),
    row(
        0x33,
        false,
        0x068,
        0x000,
        &[(RSP, 0x070), (RBX, 0x010), (RBP, 0x030)],
    ),
    row(0x37, false, 0x058, 0x058, &[(RSP, 0x060), (RBP, 0x050)]),
    row(0x3b, false, 0x008, 0x008, &[(RSP, 0x010), (RBP, 0x000)]),
    row(0x3c, false, 0x000, 0x000, &[(RSP, 0x008)]),
];

/// The same rows as `RESULTS_7` without row 0x28, for the table case. Wine omits
/// that row there.
const RESULTS_7_IN_TABLE: &[Row] = &[
    row(0x1a, false, 0x030, 0x000, &[(RSP, 0x038), (RBX, 0x010)]),
    row(
        0x1b,
        false,
        0x038,
        0x000,
        &[(RSP, 0x040), (RBX, 0x010), (RBP, 0x000)],
    ),
    row(
        0x1f,
        false,
        0x068,
        0x000,
        &[(RSP, 0x070), (RBX, 0x010), (RBP, 0x030)],
    ),
    row(
        0x24,
        false,
        0x068,
        0x000,
        &[(RSP, 0x070), (RBX, 0x010), (RBP, 0x030)],
    ),
    row(
        0x2d,
        false,
        0x068,
        0x000,
        &[(RSP, 0x070), (RBX, 0x010), (RBP, 0x030)],
    ),
    row(
        0x32,
        false,
        0x068,
        0x000,
        &[(RSP, 0x070), (RBX, 0x010), (RBP, 0x030)],
    ),
    row(
        0x33,
        false,
        0x068,
        0x000,
        &[(RSP, 0x070), (RBX, 0x010), (RBP, 0x030)],
    ),
    row(0x37, false, 0x058, 0x058, &[(RSP, 0x060), (RBP, 0x050)]),
    row(0x3b, false, 0x008, 0x008, &[(RSP, 0x010), (RBP, 0x000)]),
    row(0x3c, false, 0x000, 0x000, &[(RSP, 0x008)]),
];

/// Results for the lea epilog. Row 0x05 is the `pop %rbp` that follows the lea.
const RESULTS_LEA_EPILOG: &[Row] = &[
    row(0x00, false, 0x000, 0x000, &[(RSP, 0x008)]),
    row(0x01, false, 0x038, 0x000, &[(RSP, 0x040), (RBP, 0x030)]),
    row(0x05, false, 0x008, 0x000, &[(RSP, 0x010), (RBP, 0x000)]),
];

fn at(offset: u64) -> u64 {
    STACK_BASE + offset
}

fn stack_bytes() -> Vec<u8> {
    (0u64..256)
        .flat_map(|word| (word * 8).to_le_bytes())
        .collect()
}

fn stack_with_first_word(value: u64) -> Vec<u8> {
    let mut bytes = stack_bytes();
    bytes
        .get_mut(..8)
        .expect("stack has a first word")
        .copy_from_slice(&value.to_le_bytes());
    bytes
}

fn image_bytes(parts: &[(u32, &[u8])]) -> Vec<u8> {
    let mut image = vec![0u8; IMAGE_SIZE];
    for (offset, bytes) in parts {
        let start = usize::try_from(*offset).expect("offset fits in usize");
        let end = start + bytes.len();
        image
            .get_mut(start..end)
            .expect("blob fits in the image")
            .copy_from_slice(bytes);
    }
    image
}

fn rf(begin: u32, end: u32, unwind_data: u32) -> RuntimeFunction {
    RuntimeFunction {
        begin_address: begin,
        end_address: end,
        unwind_data,
    }
}

fn rf_bytes(function: RuntimeFunction) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(12);
    bytes.extend(function.begin_address.to_le_bytes());
    bytes.extend(function.end_address.to_le_bytes());
    bytes.extend(function.unwind_data.to_le_bytes());
    bytes
}

fn table_for(image: &[u8], functions: Vec<RuntimeFunction>) -> FunctionTable<'_> {
    FunctionTable::new(Memory::new(IMAGE_BASE, image), functions)
        .expect("table bounds fit in 64 bits")
}

fn virtual_unwind_in_image(
    image: &[u8],
    kind: u32,
    function: Option<RuntimeFunction>,
    pc: u64,
    gpr: [u64; 16],
    stack: &Memory<'_>,
) -> Result<VirtualUnwind, UnwindError> {
    let table = table_for(image, Vec::new());
    virtual_unwind(kind, &table, function, pc, gpr, stack)
}

fn initial_gpr(rbp_offset: u64) -> [u64; 16] {
    let mut gpr = [0x5555_5555_5555_5555; 16];
    gpr[usize::from(RSP)] = at(0);
    gpr[usize::from(RBP)] = at(rbp_offset);
    gpr
}

fn listed(row: &Row, reg: u8) -> Option<i64> {
    row.regs
        .iter()
        .find(|(candidate, _)| *candidate == reg)
        .map(|(_, value)| *value)
}

/// Checks each row of a Wine result table against `virtual_unwind`. The table
/// lists every register that Wine sets, so each other register must stay at its
/// initial value and must not be reported as restored.
fn check_rows(
    table: &FunctionTable<'_>,
    function: Option<RuntimeFunction>,
    rbp_offset: u64,
    rows: &[Row],
) {
    let stack_data = stack_bytes();
    let stack = Memory::new(STACK_BASE, &stack_data);
    let initial = initial_gpr(rbp_offset);
    for row in rows {
        let pc = IMAGE_BASE + u64::from(CODE_OFFSET + row.offset);
        let result = virtual_unwind(UNW_FLAG_EHANDLER, table, function, pc, initial, &stack)
            .unwrap_or_else(|err| panic!("offset {:#x}: unwind failed: {err}", row.offset));
        let label = format!("offset {:#x}", row.offset);

        assert_eq!(result.rip, row.rip, "{label}: rip");
        assert_eq!(result.frame, at(row.frame), "{label}: frame");

        let rsp_value = listed(row, RSP).expect("every row lists rsp");
        let expected_rsp = if rsp_value < 0 {
            rsp_value.unsigned_abs()
        } else {
            at(rsp_value.unsigned_abs())
        };
        assert_eq!(result.gpr[usize::from(RSP)], expected_rsp, "{label}: rsp");
        assert_eq!(
            result.integer_saved[usize::from(RSP)],
            None,
            "{label}: rsp is not restored from memory"
        );
        assert_eq!(
            result.machine_frame,
            rsp_value < 0,
            "{label}: machine frame"
        );

        for reg in (0..16u8).filter(|candidate| *candidate != RSP) {
            let index = usize::from(reg);
            if let Some(value) = listed(row, reg) {
                assert_eq!(result.gpr[index], value.unsigned_abs(), "{label}: r{reg}");
                assert_eq!(
                    result.integer_saved[index],
                    Some(at(value.unsigned_abs())),
                    "{label}: r{reg} save address"
                );
            } else {
                assert_eq!(
                    result.integer_saved[index], None,
                    "{label}: r{reg} must not be restored"
                );
                assert_eq!(
                    result.gpr[index], initial[index],
                    "{label}: r{reg} unchanged"
                );
            }
        }

        if row.handler {
            assert_eq!(
                result.handler,
                Some(IMAGE_BASE + u64::from(HANDLER_RVA)),
                "{label}: handler"
            );
            let data = result.handler_data.expect("handler data is set");
            assert_eq!(
                table.image().read_u32(data),
                Ok(0x0807_0605),
                "{label}: handler data"
            );
        } else {
            assert_eq!(result.handler, None, "{label}: no handler");
            assert_eq!(result.handler_data, None, "{label}: no handler data");
        }
    }
}

fn tail_jump_ff(rex: u8, op: u8) -> Vec<u8> {
    let mut function = vec![0x55, 0x90, 0x5d];
    if rex != 0 {
        function.push(0x40 | rex);
    }
    function.extend([0xff, op]);
    function.resize(14, 0);
    function.push(0xc3);
    function
}

#[test]
fn function_0_prolog_epilog_and_handler() {
    let image = image_bytes(&[(CODE_OFFSET, FUNCTION_0), (UNWIND_OFFSET, UNWIND_INFO_0)]);
    let table = table_for(&image, Vec::new());
    check_rows(&table, Some(rf(1024, 1078, 2048)), 0x40, RESULTS_0);
}

#[test]
fn function_1_alloc_small_and_pushes() {
    let image = image_bytes(&[(CODE_OFFSET, FUNCTION_1), (UNWIND_OFFSET, UNWIND_INFO_1)]);
    let table = table_for(&image, Vec::new());
    check_rows(&table, Some(rf(1024, 1047, 2048)), 0x50, RESULTS_1);
}

#[test]
fn function_2_push_machframe() {
    let image = image_bytes(&[(CODE_OFFSET, FUNCTION_2), (UNWIND_OFFSET, UNWIND_INFO_2)]);
    let table = table_for(&image, Vec::new());
    check_rows(&table, Some(rf(1024, 1029, 2048)), 0x50, RESULTS_2);
}

#[test]
fn function_2_push_machframe_error_code() {
    let image = image_bytes(&[(CODE_OFFSET, FUNCTION_2), (UNWIND_OFFSET, UNWIND_INFO_3)]);
    let table = table_for(&image, Vec::new());
    check_rows(&table, Some(rf(1024, 1029, 2048)), 0x50, RESULTS_3);
}

#[test]
fn chained_machine_frame_opcode_is_ignored() {
    let code_bytes = [0x90, 0x90, 0xc3];
    let version_flags = u8::try_from(1 | (UNW_FLAG_CHAININFO << 3))
        .expect("version and chain flag fit in the header byte");
    let chain_info = [version_flags, 0x00, 0x01, 0x00, 0x00, 0x0a, 0x00, 0x00];
    let next_function = rf_bytes(rf(CODE_OFFSET, CODE_OFFSET + 3, UNWIND_OFFSET + 0x40));
    let final_info = [0x01, 0x00, 0x00, 0x00];
    let image = image_bytes(&[
        (CODE_OFFSET, &code_bytes),
        (UNWIND_OFFSET, &chain_info),
        (UNWIND_OFFSET + 8, next_function.as_slice()),
        (UNWIND_OFFSET + 0x40, &final_info),
    ]);
    let table = table_for(&image, Vec::new());
    let stack_data = stack_with_first_word(0x1234);
    let stack = Memory::new(STACK_BASE, &stack_data);
    let result = virtual_unwind(
        UNW_FLAG_EHANDLER,
        &table,
        Some(rf(CODE_OFFSET, CODE_OFFSET + 3, UNWIND_OFFSET)),
        IMAGE_BASE + u64::from(CODE_OFFSET + 1),
        initial_gpr(0x50),
        &stack,
    )
    .expect("chained unwind succeeds");

    assert_eq!(
        result.rip, 0x1234,
        "the regular stack return address is used"
    );
    assert_eq!(
        result.gpr[usize::from(RSP)],
        at(8),
        "rsp advances past the return address"
    );
    assert!(
        !result.machine_frame,
        "a chained machine-frame opcode is ignored"
    );
}

#[test]
fn function_4_no_opcodes_handler() {
    let image = image_bytes(&[(CODE_OFFSET, FUNCTION_4), (UNWIND_OFFSET, UNWIND_INFO_4)]);
    let table = table_for(&image, Vec::new());
    let function = rf(1024, 1027, 2048);
    check_rows(&table, Some(function), 0x50, RESULTS_4);

    let stack_data = stack_bytes();
    let stack = Memory::new(STACK_BASE, &stack_data);
    let result = virtual_unwind(
        UNW_FLAG_NHANDLER,
        &table,
        Some(function),
        IMAGE_BASE + u64::from(CODE_OFFSET + 1),
        initial_gpr(0x50),
        &stack,
    )
    .expect("unwind succeeds without a handler");
    assert_eq!(result.handler, None);
    assert_eq!(result.handler_data, None);
}

#[test]
fn termination_handler_is_returned_when_requested() {
    let code_bytes = [0x90, 0x90, 0xc3];
    let version_flags = u8::try_from(1 | (UNW_FLAG_UHANDLER << 3))
        .expect("version and termination-handler flag fit in the header byte");
    let handler_info = [
        version_flags,
        0x00,
        0x00,
        0x00,
        0x00,
        0x02,
        0x00,
        0x00,
        0x05,
        0x06,
        0x07,
        0x08,
    ];
    let image = image_bytes(&[(CODE_OFFSET, &code_bytes), (UNWIND_OFFSET, &handler_info)]);
    let stack_data = stack_bytes();
    let stack = Memory::new(STACK_BASE, &stack_data);
    let result = virtual_unwind_in_image(
        &image,
        UNW_FLAG_UHANDLER,
        Some(rf(CODE_OFFSET, CODE_OFFSET + 3, UNWIND_OFFSET)),
        IMAGE_BASE + u64::from(CODE_OFFSET + 1),
        initial_gpr(0x50),
        &stack,
    )
    .expect("termination handler is returned");

    assert_eq!(
        result.handler,
        Some(IMAGE_BASE + u64::from(HANDLER_RVA)),
        "the requested termination handler is reported"
    );
    assert_eq!(
        result.handler_data,
        Some(IMAGE_BASE + u64::from(UNWIND_OFFSET + 8)),
        "handler data follows the handler RVA"
    );
}

#[test]
fn function_6_1_jump_out_is_epilog() {
    let image = image_bytes(&[(CODE_OFFSET, FUNCTION_6_1), (UNWIND_OFFSET, UNWIND_INFO_6)]);
    let table = table_for(&image, Vec::new());
    check_rows(&table, Some(rf(1024, 1031, 2048)), 0, RESULTS_6_EPILOGUE);
}

#[test]
fn function_6_2_jump_inside_is_body() {
    let image = image_bytes(&[(CODE_OFFSET, FUNCTION_6_2), (UNWIND_OFFSET, UNWIND_INFO_6)]);
    let table = table_for(&image, Vec::new());
    check_rows(&table, Some(rf(1024, 1031, 2048)), 0, RESULTS_6_BODY);
}

#[test]
fn function_6_3_far_jump_is_epilog() {
    let image = image_bytes(&[(CODE_OFFSET, FUNCTION_6_3), (UNWIND_OFFSET, UNWIND_INFO_6)]);
    let table = table_for(&image, Vec::new());
    check_rows(&table, Some(rf(1024, 1034, 2048)), 0, RESULTS_6_EPILOGUE);
}

#[test]
fn tail_jump_ff_opcode_loop() {
    for rex in 0..=8u8 {
        for op in 0..=255u8 {
            let function = tail_jump_ff(rex, op);
            let image = image_bytes(&[
                (CODE_OFFSET, function.as_slice()),
                (UNWIND_OFFSET, UNWIND_INFO_6),
            ]);
            let table = table_for(&image, Vec::new());
            // Indirect `jmp` through memory (`0x25`) is an epilog with no REX or with
            // REX.W. A register `jmp` with REX.W is an epilog when its reg field is 4.
            let is_epilog =
                ((rex == 0 || rex == 8) && op == 0x25) || (rex == 8 && ((op >> 3) & 7) == 4);
            let rows = if is_epilog {
                RESULTS_6_EPILOGUE
            } else {
                RESULTS_6_BODY
            };
            check_rows(&table, Some(rf(1024, 1039, 2048)), 0, rows);
        }
    }
}

#[test]
fn function_7_chained_unwind_info() {
    let image = image_bytes(&[(CODE_OFFSET, FUNCTION_7), (UNWIND_OFFSET, UNWIND_INFO_7)]);
    let table = table_for(&image, Vec::new());
    check_rows(&table, Some(rf(1050, 1085, 2048)), 0x30, RESULTS_7);
}

#[test]
fn add_function_table_jump_to_same_start() {
    let image = image_bytes(&[(CODE_OFFSET, FUNCTION_6_1), (UNWIND_OFFSET, UNWIND_INFO_6)]);
    let table = table_for(&image, vec![rf(1024, 1032, 0)]);
    check_rows(&table, Some(rf(1024, 1031, 2048)), 0, RESULTS_6_BODY);
}

#[test]
fn add_function_table_jump_into_wider_range() {
    let image = image_bytes(&[(CODE_OFFSET, FUNCTION_6_1), (UNWIND_OFFSET, UNWIND_INFO_6)]);
    let table = table_for(&image, vec![rf(1023, 1032, 0)]);
    check_rows(&table, Some(rf(1024, 1031, 2048)), 0, RESULTS_6_EPILOGUE);
}

#[test]
fn add_function_table_jump_into_chained_function() {
    let image = image_bytes(&[(CODE_OFFSET, FUNCTION_7), (UNWIND_OFFSET, UNWIND_INFO_7)]);
    let table = table_for(&image, vec![rf(1024, 1050, 0)]);
    check_rows(&table, Some(rf(1050, 1085, 2048)), 0x30, RESULTS_7_IN_TABLE);
}

#[test]
fn chained_jump_into_parent_function_uses_unwind_codes() {
    let image = image_bytes(&[(CODE_OFFSET, FUNCTION_7), (UNWIND_OFFSET, UNWIND_INFO_7)]);
    let table = table_for(&image, vec![rf(1024, 1050, 0)]);
    let jump_row = [row(
        0x28,
        false,
        0x068,
        0x000,
        &[(RSP, 0x070), (RBX, 0x010), (RBP, 0x030)],
    )];
    check_rows(&table, Some(rf(1050, 1085, 2048)), 0x30, &jump_row);
}

#[test]
fn epilog_jumps_propagate_truncated_table_chain_errors() {
    let image_end = u32::try_from(IMAGE_SIZE).expect("test image size fits in an RVA");
    let bad_chain_rva = image_end | 1;
    let target_rva = CODE_OFFSET + 0x20;
    let unwind_info = [0x01, 0x00, 0x01, 0x00, 0x00, 0x07];
    let stack_data = stack_bytes();
    let stack = Memory::new(STACK_BASE, &stack_data);

    let near_jump = [0xe9, 0x1b, 0x00, 0x00, 0x00];
    let near_image = image_bytes(&[(CODE_OFFSET, &near_jump), (UNWIND_OFFSET, &unwind_info)]);
    let near_table = table_for(
        &near_image,
        vec![rf(target_rva, target_rva + 4, bad_chain_rva)],
    );
    let near_error = virtual_unwind(
        UNW_FLAG_EHANDLER,
        &near_table,
        Some(rf(CODE_OFFSET, CODE_OFFSET + 5, UNWIND_OFFSET)),
        IMAGE_BASE + u64::from(CODE_OFFSET),
        initial_gpr(0x50),
        &stack,
    )
    .expect_err("near epilog jump propagates malformed table chain");
    assert_eq!(
        near_error,
        UnwindError::OutOfBounds {
            address: IMAGE_BASE + u64::from(image_end),
            len: 4,
        },
        "near jump target chain read is bounds-checked"
    );

    let short_jump = [0xeb, 0x1e];
    let short_image = image_bytes(&[(CODE_OFFSET, &short_jump), (UNWIND_OFFSET, &unwind_info)]);
    let short_table = table_for(
        &short_image,
        vec![rf(target_rva, target_rva + 4, bad_chain_rva)],
    );
    let short_error = virtual_unwind(
        UNW_FLAG_EHANDLER,
        &short_table,
        Some(rf(CODE_OFFSET, CODE_OFFSET + 2, UNWIND_OFFSET)),
        IMAGE_BASE + u64::from(CODE_OFFSET),
        initial_gpr(0x50),
        &stack,
    )
    .expect_err("short epilog jump propagates malformed table chain");
    assert_eq!(
        short_error,
        UnwindError::OutOfBounds {
            address: IMAGE_BASE + u64::from(image_end),
            len: 4,
        },
        "short jump target chain read is bounds-checked"
    );
}

#[test]
fn epilog_jump_propagates_main_function_resolution_errors() {
    let image_end = u32::try_from(IMAGE_SIZE).expect("test image size fits in an RVA");
    let target_rva = CODE_OFFSET + 0x20;
    let near_jump = [0xe9, 0x1b, 0x00, 0x00, 0x00];
    let unwind_info = [0x01, 0x00, 0x01, 0x00, 0x00, 0x07];
    let stack_data = stack_bytes();
    let stack = Memory::new(STACK_BASE, &stack_data);

    let plain_image = image_bytes(&[(CODE_OFFSET, &near_jump), (UNWIND_OFFSET, &unwind_info)]);
    let plain_table = table_for(
        &plain_image,
        vec![rf(target_rva, target_rva + 4, image_end)],
    );
    let plain_error = virtual_unwind(
        UNW_FLAG_EHANDLER,
        &plain_table,
        Some(rf(CODE_OFFSET, CODE_OFFSET + 5, UNWIND_OFFSET)),
        IMAGE_BASE + u64::from(CODE_OFFSET),
        initial_gpr(0x50),
        &stack,
    )
    .expect_err("unreadable main-function unwind info is rejected");
    assert_eq!(
        plain_error,
        UnwindError::OutOfBounds {
            address: IMAGE_BASE + u64::from(image_end),
            len: 4,
        },
        "main-function header read is bounds-checked"
    );

    let chained_info_offset = image_end - 8;
    let chained_info = [0x21, 0x00, 0x01, 0x00, 0x00, 0x07, 0x00, 0x00];
    let chained_image = image_bytes(&[
        (CODE_OFFSET, &near_jump),
        (chained_info_offset, &chained_info),
    ]);
    let chained_table = table_for(&chained_image, vec![rf(target_rva, target_rva + 4, 0)]);
    let chained_error = virtual_unwind(
        UNW_FLAG_EHANDLER,
        &chained_table,
        Some(rf(CODE_OFFSET, CODE_OFFSET + 5, chained_info_offset)),
        IMAGE_BASE + u64::from(CODE_OFFSET),
        initial_gpr(0x50),
        &stack,
    )
    .expect_err("unreadable chained runtime function is rejected");
    assert_eq!(
        chained_error,
        UnwindError::OutOfBounds {
            address: IMAGE_BASE + u64::from(image_end),
            len: 4,
        },
        "main-function chain read is bounds-checked"
    );
}

#[test]
fn epilog_jump_reports_a_cycle_in_the_main_function_chain() {
    let chain_info = [0x21, 0x00, 0x01, 0x00, 0x00, 0x07, 0x00, 0x00];
    let chained_function = rf_bytes(rf(0x40, 0x45, 0x10));
    let near_jump = [0xe9, 0x1b, 0x00, 0x00, 0x00];
    let mut image = vec![0_u8; 0x80];
    image
        .get_mut(0x10..0x18)
        .expect("chain info fits in the image")
        .copy_from_slice(&chain_info);
    image
        .get_mut(0x18..0x24)
        .expect("chained runtime function fits in the image")
        .copy_from_slice(chained_function.as_slice());
    image
        .get_mut(0x40..0x45)
        .expect("near jump fits in the image")
        .copy_from_slice(&near_jump);
    let table = table_for(&image, vec![rf(0x60, 0x68, 0)]);
    let stack_data = stack_bytes();
    let stack = Memory::new(STACK_BASE, &stack_data);
    let error = virtual_unwind(
        UNW_FLAG_EHANDLER,
        &table,
        Some(rf(0x40, 0x45, 0x10)),
        IMAGE_BASE + 0x40,
        initial_gpr(0x50),
        &stack,
    )
    .expect_err("cyclic main-function chain is rejected while classifying the jump");

    assert_eq!(error, UnwindError::ChainTooLong);
}

#[test]
fn virtual_unwind_rejects_a_cycle_in_chained_unwind_info() {
    let chain_info = [0x21, 0x00, 0x00, 0x00];
    let chained_function = rf_bytes(rf(0x20, 0x30, 0x10));
    let mut image = vec![0_u8; 64];
    image
        .get_mut(0x10..0x14)
        .expect("chain header fits in the image")
        .copy_from_slice(&chain_info);
    image
        .get_mut(0x14..0x20)
        .expect("chained runtime function fits in the image")
        .copy_from_slice(chained_function.as_slice());
    let stack_data = stack_bytes();
    let stack = Memory::new(STACK_BASE, &stack_data);
    let error = virtual_unwind_in_image(
        &image,
        UNW_FLAG_EHANDLER,
        Some(rf(0x20, 0x30, 0x10)),
        IMAGE_BASE + 0x20,
        initial_gpr(0x50),
        &stack,
    )
    .expect_err("cyclic chained unwind info is rejected");

    assert_eq!(error, UnwindError::ChainTooLong);
}

#[test]
fn leaf_function_reads_return_address_from_stack() {
    let image = image_bytes(&[]);
    let table = table_for(&image, Vec::new());
    let stack_data = stack_with_first_word(0x1234);
    let stack = Memory::new(STACK_BASE, &stack_data);
    let result = virtual_unwind(
        UNW_FLAG_EHANDLER,
        &table,
        None,
        IMAGE_BASE + u64::from(CODE_OFFSET),
        initial_gpr(0x50),
        &stack,
    )
    .expect("leaf unwind succeeds");
    assert_eq!(result.rip, 0x1234);
    assert_eq!(result.frame, at(0));
    assert_eq!(result.gpr[usize::from(RSP)], at(8));
    assert_eq!(result.handler, None);
    assert!(!result.machine_frame);
}

#[test]
fn lea_epilog_restores_rsp_from_rbp() {
    let image = image_bytes(&[
        (CODE_OFFSET, FUNCTION_LEA_EPILOG),
        (UNWIND_OFFSET, UNWIND_INFO_6),
    ]);
    let table = table_for(&image, Vec::new());
    check_rows(&table, Some(rf(1024, 1031, 2048)), 0x40, RESULTS_LEA_EPILOG);
}

#[test]
fn unsupported_version_is_rejected() {
    let image = image_bytes(&[
        (CODE_OFFSET, FUNCTION_2),
        (UNWIND_OFFSET, UNSUPPORTED_VERSION_INFO),
    ]);
    let table = table_for(&image, Vec::new());
    let stack_data = stack_bytes();
    let stack = Memory::new(STACK_BASE, &stack_data);
    let err = virtual_unwind(
        UNW_FLAG_EHANDLER,
        &table,
        Some(rf(1024, 1029, 2048)),
        IMAGE_BASE + u64::from(CODE_OFFSET + 1),
        initial_gpr(0x50),
        &stack,
    )
    .expect_err("version 3 is not supported");
    assert_eq!(err, UnwindError::UnsupportedVersion(3));
    assert_eq!(err.status(), STATUS_BAD_FUNCTION_TABLE);
}

#[test]
fn virtual_unwind_reports_missing_return_words_for_leaf_and_body_frames() {
    let no_code_info = [0x01, 0x00, 0x00, 0x00];
    let image = image_bytes(&[(UNWIND_OFFSET, &no_code_info)]);
    let empty_stack_data: [u8; 0] = [];
    let empty_stack = Memory::new(STACK_BASE, &empty_stack_data);

    let leaf_error = virtual_unwind_in_image(
        &image,
        UNW_FLAG_EHANDLER,
        None,
        IMAGE_BASE + u64::from(CODE_OFFSET),
        initial_gpr(0x50),
        &empty_stack,
    )
    .expect_err("leaf unwind requires a return word on the stack");
    assert_eq!(
        leaf_error,
        UnwindError::OutOfBounds {
            address: STACK_BASE,
            len: 8,
        },
        "leaf unwind reports the missing return word"
    );

    let body_error = virtual_unwind_in_image(
        &image,
        UNW_FLAG_EHANDLER,
        Some(rf(CODE_OFFSET, CODE_OFFSET + 3, UNWIND_OFFSET)),
        IMAGE_BASE + u64::from(CODE_OFFSET + 1),
        initial_gpr(0x50),
        &empty_stack,
    )
    .expect_err("body unwind requires a return word after its codes");
    assert_eq!(
        body_error,
        UnwindError::OutOfBounds {
            address: STACK_BASE,
            len: 8,
        },
        "body unwind reports the missing return word"
    );
}

#[test]
fn virtual_unwind_reports_stack_bounds_for_restore_opcodes() {
    let code_bytes = [0x90, 0x90, 0xc3];
    let empty_stack_data: [u8; 0] = [];
    let empty_stack = Memory::new(STACK_BASE, &empty_stack_data);
    let restore_infos: [(&[u8], usize, &str); 3] = [
        (&[0x01, 0x00, 0x01, 0x00, 0x01, 0x50], 8, "UWOP_PUSH_NONVOL"),
        (
            &[0x01, 0x00, 0x02, 0x00, 0x01, 0x34, 0x00, 0x00],
            8,
            "UWOP_SAVE_NONVOL",
        ),
        (
            &[0x01, 0x00, 0x02, 0x00, 0x01, 0x68, 0x00, 0x00],
            16,
            "UWOP_SAVE_XMM128",
        ),
    ];

    for (info_bytes, expected_len, opcode_name) in restore_infos {
        let image = image_bytes(&[(CODE_OFFSET, &code_bytes), (UNWIND_OFFSET, info_bytes)]);
        let error = virtual_unwind_in_image(
            &image,
            UNW_FLAG_EHANDLER,
            Some(rf(CODE_OFFSET, CODE_OFFSET + 3, UNWIND_OFFSET)),
            IMAGE_BASE + u64::from(CODE_OFFSET + 1),
            initial_gpr(0x50),
            &empty_stack,
        )
        .expect_err("restore opcode must report a missing stack read");
        assert_eq!(
            error,
            UnwindError::OutOfBounds {
                address: STACK_BASE,
                len: expected_len,
            },
            "{opcode_name} reports its required stack read"
        );
    }
}

#[test]
fn virtual_unwind_reports_machine_frame_stack_bounds() {
    let code_bytes = [0x90, 0x90, 0xc3];
    let machine_frame_info = [0x01, 0x00, 0x01, 0x00, 0x01, 0x0a];
    let error_code_info = [0x01, 0x00, 0x01, 0x00, 0x01, 0x1a];
    let machine_function = rf(CODE_OFFSET, CODE_OFFSET + 3, UNWIND_OFFSET);
    let pc = IMAGE_BASE + u64::from(CODE_OFFSET + 1);
    let machine_image = image_bytes(&[
        (CODE_OFFSET, &code_bytes),
        (UNWIND_OFFSET, &machine_frame_info),
    ]);
    let empty_stack_data: [u8; 0] = [];
    let empty_stack = Memory::new(STACK_BASE, &empty_stack_data);
    let first_read_error = virtual_unwind_in_image(
        &machine_image,
        UNW_FLAG_EHANDLER,
        Some(machine_function),
        pc,
        initial_gpr(0x50),
        &empty_stack,
    )
    .expect_err("machine frame requires its instruction pointer on the stack");
    assert_eq!(
        first_read_error,
        UnwindError::OutOfBounds {
            address: STACK_BASE,
            len: 8,
        },
        "machine-frame instruction-pointer read is bounds-checked"
    );

    let first_word_data = [0_u8; 8];
    let first_word_stack = Memory::new(STACK_BASE, &first_word_data);
    let second_read_error = virtual_unwind_in_image(
        &machine_image,
        UNW_FLAG_EHANDLER,
        Some(machine_function),
        pc,
        initial_gpr(0x50),
        &first_word_stack,
    )
    .expect_err("machine frame requires the saved stack pointer");
    assert_eq!(
        second_read_error,
        UnwindError::OutOfBounds {
            address: STACK_BASE + 24,
            len: 8,
        },
        "machine-frame stack-pointer read is bounds-checked"
    );

    let error_image = image_bytes(&[
        (CODE_OFFSET, &code_bytes),
        (UNWIND_OFFSET, &error_code_info),
    ]);
    let error_code_read = virtual_unwind_in_image(
        &error_image,
        UNW_FLAG_EHANDLER,
        Some(machine_function),
        pc,
        initial_gpr(0x50),
        &first_word_stack,
    )
    .expect_err("error-code machine frame advances rsp before reading");
    assert_eq!(
        error_code_read,
        UnwindError::OutOfBounds {
            address: STACK_BASE + 8,
            len: 8,
        },
        "error-code machine frame skips the error-code word"
    );
}

#[test]
fn virtual_unwind_reports_truncated_unwind_metadata() {
    let image_end = u32::try_from(IMAGE_SIZE).expect("test image size fits in an RVA");
    let code_bytes = [0x90, 0x90, 0xc3];
    let pc = IMAGE_BASE + u64::from(CODE_OFFSET + 1);
    let stack_data = stack_bytes();
    let stack = Memory::new(STACK_BASE, &stack_data);

    let header_image = image_bytes(&[(CODE_OFFSET, &code_bytes)]);
    let header_error = virtual_unwind_in_image(
        &header_image,
        UNW_FLAG_EHANDLER,
        Some(rf(CODE_OFFSET, CODE_OFFSET + 3, image_end)),
        pc,
        initial_gpr(0x50),
        &stack,
    )
    .expect_err("unwind-info header outside the image is rejected");
    assert_eq!(
        header_error,
        UnwindError::OutOfBounds {
            address: IMAGE_BASE + u64::from(image_end),
            len: 4,
        },
        "missing unwind-info header bytes are reported"
    );

    let slot_offset = image_end - 4;
    let slot_header = [0x01, 0x00, 0x01, 0x00];
    let slot_image = image_bytes(&[(CODE_OFFSET, &code_bytes), (slot_offset, &slot_header)]);
    let slot_error = virtual_unwind_in_image(
        &slot_image,
        UNW_FLAG_EHANDLER,
        Some(rf(CODE_OFFSET, CODE_OFFSET + 3, slot_offset)),
        pc,
        initial_gpr(0x50),
        &stack,
    )
    .expect_err("unwind-code slot outside the image is rejected");
    assert_eq!(
        slot_error,
        UnwindError::OutOfBounds {
            address: IMAGE_BASE + u64::from(image_end),
            len: 2,
        },
        "missing unwind-code slot bytes are reported"
    );

    let operand_offset = image_end - 6;
    let truncated_large_allocation = [0x01, 0x00, 0x02, 0x00, 0x01, 0x01];
    let operand_image = image_bytes(&[
        (CODE_OFFSET, &code_bytes),
        (operand_offset, &truncated_large_allocation),
    ]);
    let operand_error = virtual_unwind_in_image(
        &operand_image,
        UNW_FLAG_EHANDLER,
        Some(rf(CODE_OFFSET, CODE_OFFSET + 3, operand_offset)),
        pc,
        initial_gpr(0x50),
        &stack,
    )
    .expect_err("large-allocation operand outside the image is rejected");
    assert_eq!(
        operand_error,
        UnwindError::OutOfBounds {
            address: IMAGE_BASE + u64::from(image_end),
            len: 2,
        },
        "missing large-allocation operand bytes are reported"
    );
}

#[test]
fn virtual_unwind_reports_truncated_epilog_reads() {
    let image_end = u32::try_from(IMAGE_SIZE).expect("test image size fits in an RVA");
    let last_byte_rva = image_end - 1;
    let unwind_info = [0x01, 0x00, 0x01, 0x00, 0x01, 0x50];
    let function = rf(last_byte_rva, image_end, UNWIND_OFFSET);
    let pc = IMAGE_BASE + u64::from(last_byte_rva);
    let stack_data = stack_bytes();
    let stack = Memory::new(STACK_BASE, &stack_data);

    let rex_prefix = [0x48];
    let prefix_image = image_bytes(&[(last_byte_rva, &rex_prefix), (UNWIND_OFFSET, &unwind_info)]);
    let prefix_error = virtual_unwind_in_image(
        &prefix_image,
        UNW_FLAG_EHANDLER,
        Some(function),
        pc,
        initial_gpr(0x50),
        &stack,
    )
    .expect_err("epilog prefix without an opcode is rejected");
    assert_eq!(
        prefix_error,
        UnwindError::OutOfBounds {
            address: IMAGE_BASE + u64::from(image_end),
            len: 1,
        },
        "truncated epilog prefix reports the missing opcode"
    );

    let ret_imm = [0xc2];
    let ret_imm_image = image_bytes(&[(last_byte_rva, &ret_imm), (UNWIND_OFFSET, &unwind_info)]);
    let ret_imm_error = virtual_unwind_in_image(
        &ret_imm_image,
        UNW_FLAG_EHANDLER,
        Some(function),
        pc,
        initial_gpr(0x50),
        &stack,
    )
    .expect_err("ret-imm epilog without its immediate is rejected");
    assert_eq!(
        ret_imm_error,
        UnwindError::OutOfBounds {
            address: IMAGE_BASE + u64::from(image_end),
            len: 2,
        },
        "truncated ret-imm operand is reported"
    );
}

#[test]
fn virtual_unwind_reports_epilog_return_stack_bounds() {
    let code_bytes = [0x90, 0xc3];
    let unwind_info = [0x01, 0x00, 0x01, 0x00, 0x01, 0x50];
    let image = image_bytes(&[(CODE_OFFSET, &code_bytes), (UNWIND_OFFSET, &unwind_info)]);
    let empty_stack_data: [u8; 0] = [];
    let empty_stack = Memory::new(STACK_BASE, &empty_stack_data);
    let error = virtual_unwind_in_image(
        &image,
        UNW_FLAG_EHANDLER,
        Some(rf(CODE_OFFSET, CODE_OFFSET + 2, UNWIND_OFFSET)),
        IMAGE_BASE + u64::from(CODE_OFFSET + 1),
        initial_gpr(0x50),
        &empty_stack,
    )
    .expect_err("epilog return needs a stack return word");
    assert_eq!(
        error,
        UnwindError::OutOfBounds {
            address: STACK_BASE,
            len: 8,
        },
        "epilog return reports the missing stack word"
    );
}

#[test]
fn epilog_pop_and_ret_imm_report_stack_bounds() {
    let unwind_info = [0x01, 0x00, 0x01, 0x00, 0x01, 0x50];
    let empty_stack_data: [u8; 0] = [];
    let empty_stack = Memory::new(STACK_BASE, &empty_stack_data);

    let pop_code = [0x5d, 0xc3];
    let pop_image = image_bytes(&[(CODE_OFFSET, &pop_code), (UNWIND_OFFSET, &unwind_info)]);
    let pop_error = virtual_unwind_in_image(
        &pop_image,
        UNW_FLAG_EHANDLER,
        Some(rf(CODE_OFFSET, CODE_OFFSET + 2, UNWIND_OFFSET)),
        IMAGE_BASE + u64::from(CODE_OFFSET),
        initial_gpr(0x50),
        &empty_stack,
    )
    .expect_err("epilog pop requires a saved nonvolatile register");
    assert_eq!(
        pop_error,
        UnwindError::OutOfBounds {
            address: STACK_BASE,
            len: 8,
        },
        "epilog pop reports the missing saved register"
    );

    let ret_imm_code = [0xc2, 0x08, 0x00];
    let ret_imm_image = image_bytes(&[(CODE_OFFSET, &ret_imm_code), (UNWIND_OFFSET, &unwind_info)]);
    let ret_imm_error = virtual_unwind_in_image(
        &ret_imm_image,
        UNW_FLAG_EHANDLER,
        Some(rf(CODE_OFFSET, CODE_OFFSET + 3, UNWIND_OFFSET)),
        IMAGE_BASE + u64::from(CODE_OFFSET),
        initial_gpr(0x50),
        &empty_stack,
    )
    .expect_err("ret-imm epilog requires a return word");
    assert_eq!(
        ret_imm_error,
        UnwindError::OutOfBounds {
            address: STACK_BASE,
            len: 8,
        },
        "ret-imm reports the missing return word"
    );
}

#[test]
fn virtual_unwind_reports_truncated_handler_and_chain_records() {
    let image_end = u32::try_from(IMAGE_SIZE).expect("test image size fits in an RVA");
    let info_offset = image_end - 4;
    let code_bytes = [0x90, 0x90, 0xc3];
    let pc = IMAGE_BASE + u64::from(CODE_OFFSET + 1);
    let function = rf(CODE_OFFSET, CODE_OFFSET + 3, info_offset);
    let stack_data = stack_bytes();
    let stack = Memory::new(STACK_BASE, &stack_data);

    let handler_info = [0x09, 0x00, 0x00, 0x00];
    let handler_image = image_bytes(&[(CODE_OFFSET, &code_bytes), (info_offset, &handler_info)]);
    let handler_error = virtual_unwind_in_image(
        &handler_image,
        UNW_FLAG_EHANDLER,
        Some(function),
        pc,
        initial_gpr(0x50),
        &stack,
    )
    .expect_err("handler RVA outside the image is rejected");
    assert_eq!(
        handler_error,
        UnwindError::OutOfBounds {
            address: IMAGE_BASE + u64::from(image_end),
            len: 4,
        },
        "missing handler RVA bytes are reported"
    );

    let chain_info = [0x21, 0x00, 0x00, 0x00];
    let chain_image = image_bytes(&[(CODE_OFFSET, &code_bytes), (info_offset, &chain_info)]);
    let chain_error = virtual_unwind_in_image(
        &chain_image,
        UNW_FLAG_EHANDLER,
        Some(function),
        pc,
        initial_gpr(0x50),
        &stack,
    )
    .expect_err("chained runtime function outside the image is rejected");
    assert_eq!(
        chain_error,
        UnwindError::OutOfBounds {
            address: IMAGE_BASE + u64::from(image_end),
            len: 4,
        },
        "missing chained runtime-function bytes are reported"
    );
}

#[test]
fn truncated_read_is_out_of_bounds() {
    let short = [1u8, 2, 3];
    let memory = Memory::new(IMAGE_BASE, &short);
    let err = memory
        .read_u32(IMAGE_BASE)
        .expect_err("three bytes do not hold a u32");
    assert_eq!(
        err,
        UnwindError::OutOfBounds {
            address: IMAGE_BASE,
            len: 4,
        }
    );
    assert_eq!(err.status(), STATUS_ACCESS_VIOLATION);
    assert_eq!(
        memory.read_u8(IMAGE_BASE - 1),
        Err(UnwindError::OutOfBounds {
            address: IMAGE_BASE - 1,
            len: 1,
        })
    );
}

#[test]
fn error_status_mapping_matches_wine() {
    assert_eq!(
        UnwindError::InvalidRegister(16).status(),
        STATUS_INVALID_PARAMETER
    );
    assert_eq!(
        UnwindError::ChainTooLong.status(),
        STATUS_BAD_FUNCTION_TABLE
    );
    assert_eq!(
        UnwindError::InvalidEpilog {
            address: IMAGE_BASE
        }
        .status(),
        STATUS_BAD_FUNCTION_TABLE
    );
}

/// `UNWIND_INFO` for `push rbp; sub rsp,0x20` with the `sub` ending at offset 5.
const PROLOG_PUSH_SUB_INFO: &[u8] = &[0x01, 0x05, 0x02, 0x00, 0x05, 0x32, 0x01, 0x50];

/// `UNWIND_INFO` for `push rbp; movaps [rsp+0x10],xmm6` with the save ending at offset 6.
const SAVE_XMM6_INFO: &[u8] = &[
    0x01, 0x06, 0x03, 0x00, 0x06, 0x68, 0x01, 0x00, 0x01, 0x50, 0x00, 0x00,
];

/// Unwinds the frame at `pc_offset` of the function `code`, described by `info`.
/// The stack pointer starts at `at(0x40)`.
fn unwind_custom(code: &[u8], info: &[u8], pc_offset: u32) -> VirtualUnwind {
    let image = image_bytes(&[(CODE_OFFSET, code), (UNWIND_OFFSET, info)]);
    let table = table_for(&image, Vec::new());
    let end = CODE_OFFSET + u32::try_from(code.len()).expect("test code is short");
    let mut gpr = [0x5555_5555_5555_5555; 16];
    gpr[usize::from(RSP)] = at(0x40);
    let stack_data = stack_bytes();
    let stack = Memory::new(STACK_BASE, &stack_data);
    virtual_unwind(
        UNW_FLAG_EHANDLER,
        &table,
        Some(rf(CODE_OFFSET, end, UNWIND_OFFSET)),
        IMAGE_BASE + u64::from(CODE_OFFSET + pc_offset),
        gpr,
        &stack,
    )
    .expect("unwinding the test frame succeeds")
}

/// Checks the state after `PROLOG_PUSH_SUB_INFO` frames are unwound from an
/// epilog or from the unwind codes. `rbp` is restored from `at(0x60)`, and the
/// return address `0x68` is popped from `at(0x68)`.
fn assert_standard_return(result: &VirtualUnwind, rsp: u64) {
    assert_eq!(result.rip, 0x68, "return address");
    assert_eq!(result.gpr[usize::from(RSP)], rsp, "rsp");
    assert_eq!(result.gpr[usize::from(RBP)], 0x60, "rbp");
    assert_eq!(result.integer_saved[usize::from(RBP)], Some(at(0x60)));
    assert_eq!(result.frame, at(0x40), "frame");
    assert_eq!(result.handler, None);
    assert!(!result.machine_frame);
}

#[test]
fn epilog_add_imm32_is_interpreted() {
    let code = [
        0x55, 0x48, 0x83, 0xec, 0x20, 0x48, 0x81, 0xc4, 0x20, 0x00, 0x00, 0x00, 0x5d, 0xc3,
    ];
    let result = unwind_custom(&code, PROLOG_PUSH_SUB_INFO, 5);
    assert_standard_return(&result, at(0x70));
}

#[test]
fn epilog_ret_imm16_pops_extra_bytes() {
    let code = [
        0x55, 0x48, 0x83, 0xec, 0x20, 0x48, 0x83, 0xc4, 0x20, 0x5d, 0xc2, 0x08, 0x00,
    ];
    let result = unwind_custom(&code, PROLOG_PUSH_SUB_INFO, 5);
    assert_standard_return(&result, at(0x78));
}

#[test]
fn epilog_rep_ret_is_accepted() {
    let code = [
        0x55, 0x48, 0x83, 0xec, 0x20, 0x48, 0x83, 0xc4, 0x20, 0x5d, 0xf3, 0xc3,
    ];
    let result = unwind_custom(&code, PROLOG_PUSH_SUB_INFO, 5);
    assert_standard_return(&result, at(0x70));
}

#[test]
fn epilog_rejections_fall_back_to_unwind_codes() {
    let rejected: [&[u8]; 6] = [
        &[0x4c, 0x8d, 0x65, 0xf0],
        &[0x48, 0x8d, 0x64, 0x24, 0xf0],
        &[0x48, 0x8d, 0x6d, 0xf0],
        &[0x48, 0x8d, 0x20],
        &[0x48, 0x83, 0xc5, 0x20],
        &[0x48, 0x81, 0xc5, 0x20, 0x00, 0x00, 0x00],
    ];
    for bytes in rejected {
        let mut code = vec![0x55, 0x48, 0x83, 0xec, 0x20];
        code.extend_from_slice(bytes);
        code.extend([0x5d, 0xc3]);
        let result = unwind_custom(&code, PROLOG_PUSH_SUB_INFO, 5);
        assert_standard_return(&result, at(0x70));
    }
}

#[test]
fn epilog_scanner_reports_truncated_instruction_reads() {
    let image_end = u32::try_from(IMAGE_SIZE).expect("test image size fits in an RVA");
    let last_byte_rva = image_end - 1;
    let unwind_info = [0x01, 0x00, 0x01, 0x00, 0x00, 0x07];
    let stack_data = stack_bytes();
    let stack = Memory::new(STACK_BASE, &stack_data);
    let outside_image = image_bytes(&[(UNWIND_OFFSET, &unwind_info)]);
    let outside_error = virtual_unwind_in_image(
        &outside_image,
        UNW_FLAG_EHANDLER,
        Some(rf(CODE_OFFSET, CODE_OFFSET + 3, UNWIND_OFFSET)),
        IMAGE_BASE + u64::from(image_end),
        initial_gpr(0x50),
        &stack,
    )
    .expect_err("epilog start outside the image is rejected");
    assert_eq!(
        outside_error,
        UnwindError::OutOfBounds {
            address: IMAGE_BASE + u64::from(image_end),
            len: 1,
        },
        "epilog scanner reports a missing first byte"
    );

    let adjust_offset = image_end - 2;
    let adjustments: [(&[u8], &str); 3] = [
        (&[0x48, 0x81], "add imm32"),
        (&[0x48, 0x83], "add imm8"),
        (&[0x48, 0x8d], "lea into rsp"),
    ];
    for (bytes, instruction) in adjustments {
        let image = image_bytes(&[(adjust_offset, bytes), (UNWIND_OFFSET, &unwind_info)]);
        let error = virtual_unwind_in_image(
            &image,
            UNW_FLAG_EHANDLER,
            Some(rf(adjust_offset, image_end, UNWIND_OFFSET)),
            IMAGE_BASE + u64::from(adjust_offset),
            initial_gpr(0x50),
            &stack,
        )
        .expect_err("truncated stack-adjustment epilog is rejected");
        assert_eq!(
            error,
            UnwindError::OutOfBounds {
                address: IMAGE_BASE + u64::from(image_end),
                len: 1,
            },
            "{instruction} reports its missing ModRM byte"
        );
    }

    let tail_cases: [(&[u8], usize, &str); 6] = [
        (&[0x58], 1, "pop without a terminator"),
        (&[0x40], 1, "REX prefix without an opcode"),
        (&[0xe9], 4, "near jump without a displacement"),
        (&[0xeb], 1, "short jump without a displacement"),
        (&[0xf3], 1, "rep without ret"),
        (&[0xff], 1, "indirect jump without ModRM"),
    ];
    for (bytes, expected_len, instruction) in tail_cases {
        let image = image_bytes(&[(last_byte_rva, bytes), (UNWIND_OFFSET, &unwind_info)]);
        let error = virtual_unwind_in_image(
            &image,
            UNW_FLAG_EHANDLER,
            Some(rf(last_byte_rva, image_end, UNWIND_OFFSET)),
            IMAGE_BASE + u64::from(last_byte_rva),
            initial_gpr(0x50),
            &stack,
        )
        .expect_err("truncated epilog instruction is rejected");
        assert_eq!(
            error,
            UnwindError::OutOfBounds {
                address: IMAGE_BASE + u64::from(image_end),
                len: expected_len,
            },
            "{instruction} reports its missing bytes"
        );
    }
}

#[test]
fn epilog_and_unknown_unwind_opcodes_leave_the_frame_unchanged() {
    let code_bytes = [0x90, 0x90, 0xc3];
    let info_blobs: [&[u8]; 2] = [
        &[0x02, 0x00, 0x02, 0x00, 0x01, 0x06, 0x00, 0x00],
        &[0x01, 0x00, 0x01, 0x00, 0x01, 0x07],
    ];

    for info_bytes in info_blobs {
        let result = unwind_custom(&code_bytes, info_bytes, 1);
        assert_eq!(result.rip, 0x40, "the stack return address is preserved");
        assert_eq!(
            result.frame,
            at(0x40),
            "the original frame address is preserved"
        );
        assert_eq!(
            result.gpr[usize::from(RSP)],
            at(0x48),
            "only the return address is popped"
        );
        assert_eq!(
            result.gpr[usize::from(RBX)],
            0x5555_5555_5555_5555,
            "the no-op unwind opcode does not change rbx"
        );
        assert_eq!(
            result.integer_saved[usize::from(RBX)],
            None,
            "the no-op unwind opcode does not report rbx as restored"
        );
        assert!(!result.machine_frame, "the frame is not a machine frame");
    }
}

#[test]
fn large_allocation_and_far_saves_are_applied_during_unwind() {
    let code_bytes = [0x90; 11];
    let info_bytes = [
        0x01, 0x0a, 0x09, 0x00, // version 1, ten-byte prolog, nine code slots
        0x0a, 0x11, 0x80, 0x00, 0x00, 0x00, // ALLOC_LARGE info 1, size 0x80
        0x09, 0x35, 0x20, 0x00, 0x00, 0x00, // SAVE_NONVOL_FAR rbx, offset 0x20
        0x08, 0x69, 0x80, 0x00, 0x00, 0x00, // SAVE_XMM128_FAR xmm6, offset 0x80
    ];
    let result = unwind_custom(&code_bytes, &info_bytes, 10);

    assert_eq!(
        result.rip, 0xc0,
        "return address follows the large allocation"
    );
    assert_eq!(
        result.gpr[usize::from(RSP)],
        at(0xc8),
        "large allocation and return pop advance rsp"
    );
    assert_eq!(
        result.frame,
        at(0x40),
        "frame remains the entry stack pointer"
    );
    assert_eq!(
        result.gpr[usize::from(RBX)],
        0x60,
        "rbx is restored from its far save"
    );
    assert_eq!(
        result.integer_saved[usize::from(RBX)],
        Some(at(0x60)),
        "rbx save address uses the far displacement"
    );
    assert_eq!(
        result.float_saved[6],
        Some(at(0xc0)),
        "xmm6 save address uses the far displacement"
    );
    assert!(!result.machine_frame, "the frame is not a machine frame");
}

#[test]
fn save_xmm128_records_the_save_address() {
    let code = [0x55, 0x0f, 0x29, 0x74, 0x24, 0x10, 0x90, 0x5d, 0xc3];
    let result = unwind_custom(&code, SAVE_XMM6_INFO, 6);
    let mut gpr = [0x5555_5555_5555_5555; 16];
    gpr[usize::from(RSP)] = at(0x50);
    gpr[usize::from(RBP)] = 0x40;
    let mut integer_saved = [None; 16];
    integer_saved[usize::from(RBP)] = Some(at(0x40));
    let mut float_saved = [None; 16];
    float_saved[6] = Some(at(0x50));
    assert_eq!(
        result,
        VirtualUnwind {
            gpr,
            rip: 0x48,
            frame: at(0x40),
            integer_saved,
            float_saved,
            handler: None,
            handler_data: None,
            machine_frame: false,
        }
    );
}

#[test]
fn error_messages_name_the_failure() {
    assert_eq!(
        UnwindError::OutOfBounds {
            address: 0x10,
            len: 4,
        }
        .to_string(),
        "read of 4 bytes at 0x10 is outside the memory window"
    );
    assert_eq!(
        UnwindError::UnsupportedVersion(3).to_string(),
        "unsupported unwind info version 3"
    );
    assert_eq!(
        UnwindError::ChainTooLong.to_string(),
        "chained runtime function entries form a cycle"
    );
    assert_eq!(
        UnwindError::AddressOverflow.to_string(),
        "function table bound overflows 64 bits"
    );
    assert_eq!(
        UnwindError::InvalidRegister(16).to_string(),
        "register number 16 is out of range"
    );
    assert_eq!(
        UnwindError::InvalidEpilog { address: 0x10 }.to_string(),
        "epilog at 0x10 ends in an unsupported instruction"
    );
}

#[test]
fn memory_window_accessors() {
    let bytes = [1u8, 2];
    let memory = Memory::new(IMAGE_BASE, &bytes);
    assert_eq!(memory.base(), IMAGE_BASE);
    assert_eq!(memory.len(), 2);
    assert!(!memory.is_empty());
    assert!(Memory::new(IMAGE_BASE, &[]).is_empty());
}

#[test]
fn memory_bytes_rejects_range_end_overflow() {
    let empty: [u8; 0] = [];
    let memory = Memory::new(0, &empty);
    let address = u64::MAX;

    assert_eq!(
        memory.bytes(address, 1),
        Err(UnwindError::OutOfBounds { address, len: 1 }),
        "memory range end must not wrap"
    );
}

#[test]
fn function_table_end_overflow_is_rejected() {
    let image = image_bytes(&[]);
    let memory = Memory::new(u64::MAX - 10, &image);
    let err = FunctionTable::new(memory, vec![rf(0, 100, 0)])
        .expect_err("base plus end RVA overflows 64 bits");
    assert_eq!(err, UnwindError::AddressOverflow);
    assert_eq!(err.status(), STATUS_BAD_FUNCTION_TABLE);
}

#[test]
fn lookup_boundaries() {
    let image = image_bytes(&[]);
    let table = table_for(
        &image,
        vec![rf(0x10, 0x20, 0), rf(0x30, 0x40, 0), rf(0x50, 0x60, 0)],
    );
    let lookup = |rva: u64| {
        table
            .lookup(IMAGE_BASE + rva)
            .expect("lookup of a plain entry succeeds")
    };
    assert_eq!(lookup(0x10), Some(rf(0x10, 0x20, 0)));
    assert_eq!(lookup(0x1f), Some(rf(0x10, 0x20, 0)));
    assert_eq!(lookup(0x20), None);
    assert_eq!(lookup(0x25), None);
    assert_eq!(lookup(0x30), Some(rf(0x30, 0x40, 0)));
    assert_eq!(lookup(0x5f), Some(rf(0x50, 0x60, 0)));
    assert_eq!(lookup(0x60), None);
    assert_eq!(table.lookup(IMAGE_BASE - 1), Ok(None));
    assert_eq!(table.base(), IMAGE_BASE);
    assert_eq!(table.end(), IMAGE_BASE + 0x60);
}

#[test]
fn lookup_follows_chained_entry() {
    let chained = rf_bytes(rf(0x40, 0x50, 0));
    let image = image_bytes(&[(0x800, chained.as_slice())]);
    let table = table_for(&image, vec![rf(0x10, 0x30, 0x801)]);
    assert_eq!(table.lookup(IMAGE_BASE + 0x10), Ok(Some(rf(0x40, 0x50, 0))));
}

#[test]
fn lookup_reports_a_truncated_chained_runtime_function() {
    let empty: [u8; 0] = [];
    let memory = Memory::new(IMAGE_BASE, &empty);
    let table = FunctionTable::new(memory, vec![rf(0x10, 0x20, 0x801)])
        .expect("function table end fits in the image address space");
    let error = table
        .lookup(IMAGE_BASE + 0x10)
        .expect_err("chained entry outside the image is rejected");

    assert_eq!(
        error,
        UnwindError::OutOfBounds {
            address: IMAGE_BASE + 0x800,
            len: 4,
        },
        "chain resolution reports the missing runtime-function entry"
    );
}

#[test]
fn lookup_chain_cycle_is_too_long() {
    let cycle = rf_bytes(rf(0x10, 0x20, 0x801));
    let image = image_bytes(&[(0x800, cycle.as_slice())]);
    let table = table_for(&image, vec![rf(0x10, 0x20, 0x801)]);
    let err = table
        .lookup(IMAGE_BASE + 0x10)
        .expect_err("a self-referencing chain never ends");
    assert_eq!(err, UnwindError::ChainTooLong);
    assert_eq!(err.status(), STATUS_BAD_FUNCTION_TABLE);
}

#[test]
fn codes_decode_every_operation() {
    let memory = Memory::new(IMAGE_BASE, CODES_BLOB);
    let info = UnwindInfo::read(&memory, IMAGE_BASE).expect("header is inside the blob");
    assert_eq!(info.version, 1);
    assert_eq!(info.count, 22);

    let expected = vec![
        UnwindCode {
            index: 0,
            offset: 1,
            slots: 1,
            op: UnwindOp::PushNonvol { reg: 5 },
        },
        UnwindCode {
            index: 1,
            offset: 2,
            slots: 1,
            op: UnwindOp::AllocSmall { size: 24 },
        },
        UnwindCode {
            index: 2,
            offset: 3,
            slots: 2,
            op: UnwindOp::AllocLarge { size: 0x110 },
        },
        UnwindCode {
            index: 4,
            offset: 5,
            slots: 3,
            op: UnwindOp::AllocLarge { size: 256 },
        },
        UnwindCode {
            index: 7,
            offset: 0x0a,
            slots: 1,
            op: UnwindOp::SetFpreg,
        },
        UnwindCode {
            index: 8,
            offset: 0x0b,
            slots: 2,
            op: UnwindOp::SaveNonvol { reg: 3, offset: 16 },
        },
        UnwindCode {
            index: 10,
            offset: 0x0d,
            slots: 3,
            op: UnwindOp::SaveNonvol {
                reg: 6,
                offset: 256,
            },
        },
        UnwindCode {
            index: 13,
            offset: 0x10,
            slots: 2,
            op: UnwindOp::SaveXmm128 { xmm: 6, offset: 48 },
        },
        UnwindCode {
            index: 15,
            offset: 0x12,
            slots: 3,
            op: UnwindOp::SaveXmm128 {
                xmm: 7,
                offset: 512,
            },
        },
        UnwindCode {
            index: 18,
            offset: 0x15,
            slots: 2,
            op: UnwindOp::Epilog,
        },
        UnwindCode {
            index: 20,
            offset: 0x18,
            slots: 1,
            op: UnwindOp::PushMachframe { error_code: true },
        },
        UnwindCode {
            index: 21,
            offset: 0x19,
            slots: 1,
            op: UnwindOp::Unknown { code: 7 },
        },
    ];
    assert_eq!(info.codes(&memory).expect("codes decode"), expected);
}

#[test]
fn unwind_code_decoding_reports_truncated_slots_and_operands() {
    let header_only = [0x01, 0x00, 0x01, 0x00];
    let header_memory = Memory::new(IMAGE_BASE, &header_only);
    let info = UnwindInfo::read(&header_memory, IMAGE_BASE).expect("header is present");
    let code_error = info
        .code(&header_memory, 0)
        .expect_err("code slot after the header is missing");
    let codes_error = info
        .codes(&header_memory)
        .expect_err("codes iteration reaches the missing slot");
    assert_eq!(
        code_error,
        UnwindError::OutOfBounds {
            address: IMAGE_BASE + 4,
            len: 2,
        },
        "single-code decoding reports a truncated slot"
    );
    assert_eq!(
        codes_error, code_error,
        "bulk code decoding propagates the truncated slot"
    );

    let operand_cases: [(&[u8], usize, &str); 5] = [
        (
            &[0x01, 0x00, 0x03, 0x00, 0x00, 0x11],
            4,
            "UWOP_ALLOC_LARGE info 1",
        ),
        (&[0x01, 0x00, 0x02, 0x00, 0x00, 0x34], 2, "UWOP_SAVE_NONVOL"),
        (
            &[0x01, 0x00, 0x03, 0x00, 0x00, 0x35],
            4,
            "UWOP_SAVE_NONVOL_FAR",
        ),
        (&[0x01, 0x00, 0x02, 0x00, 0x00, 0x68], 2, "UWOP_SAVE_XMM128"),
        (
            &[0x01, 0x00, 0x03, 0x00, 0x00, 0x69],
            4,
            "UWOP_SAVE_XMM128_FAR",
        ),
    ];

    for (bytes, expected_len, opcode_name) in operand_cases {
        let memory = Memory::new(IMAGE_BASE, bytes);
        let code_info = UnwindInfo::read(&memory, IMAGE_BASE).expect("header is present");
        let error = code_info
            .code(&memory, 0)
            .expect_err("the encoded operation's operand is missing");
        assert_eq!(
            error,
            UnwindError::OutOfBounds {
                address: IMAGE_BASE + 6,
                len: expected_len,
            },
            "{opcode_name} reports its truncated operand"
        );
    }
}

#[test]
fn read_table_round_trip_and_bounds() {
    let entries = [rf(0x10, 0x20, 0x30), rf(0x40, 0x50, 0x60)];
    let bytes: Vec<u8> = entries.iter().flat_map(|entry| rf_bytes(*entry)).collect();
    let memory = Memory::new(IMAGE_BASE, &bytes);
    assert_eq!(
        RuntimeFunction::read_table(&memory, IMAGE_BASE, 2),
        Ok(entries.to_vec())
    );
    assert_eq!(
        RuntimeFunction::read_table(&memory, IMAGE_BASE, 3),
        Err(UnwindError::OutOfBounds {
            address: IMAGE_BASE + 24,
            len: 4,
        })
    );
}

#[test]
fn runtime_function_read_reports_truncated_fields() {
    let begin_only = [0x10, 0x00, 0x00, 0x00];
    let end_memory = Memory::new(IMAGE_BASE, &begin_only);
    let end_error = RuntimeFunction::read(&end_memory, IMAGE_BASE)
        .expect_err("runtime-function end field is missing");
    assert_eq!(
        end_error,
        UnwindError::OutOfBounds {
            address: IMAGE_BASE + 4,
            len: 4,
        },
        "missing end RVA is reported"
    );

    let begin_and_end = [0x10, 0x00, 0x00, 0x00, 0x20, 0x00, 0x00, 0x00];
    let unwind_memory = Memory::new(IMAGE_BASE, &begin_and_end);
    let unwind_error = RuntimeFunction::read(&unwind_memory, IMAGE_BASE)
        .expect_err("runtime-function unwind-data field is missing");
    assert_eq!(
        unwind_error,
        UnwindError::OutOfBounds {
            address: IMAGE_BASE + 8,
            len: 4,
        },
        "missing unwind-data RVA is reported"
    );
}

#[test]
fn handler_data_address_for_max_count() {
    let mut bytes = vec![0u8; 0x200];
    bytes
        .get_mut(0x100..0x104)
        .expect("header fits")
        .copy_from_slice(&[0x01, 0x00, 0xff, 0x00]);
    let memory = Memory::new(IMAGE_BASE, &bytes);
    let info = UnwindInfo::read(&memory, IMAGE_BASE + 0x100).expect("header is inside the image");
    assert_eq!(info.version, 1);
    assert_eq!(info.count, 255);
    assert_eq!(
        info.handler_data_address(),
        IMAGE_BASE + 0x100 + 4 + 2 * 256
    );
}
