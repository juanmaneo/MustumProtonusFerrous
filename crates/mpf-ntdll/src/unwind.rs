//! Safe model of the x86-64 unwinding in Wine `dlls/ntdll/unwind.c`:
//! `RUNTIME_FUNCTION` table lookup, `UNWIND_INFO` decoding (flags, prolog size,
//! unwind codes, chained entries and handler data), epilog detection, and the
//! stack and register effect of `RtlVirtualUnwind2`.
//!
//! Port notes:
//! - Memory is a [`Memory`] window: a base address plus a byte slice. Every read
//!   is bounds-checked and fails with [`UnwindError::OutOfBounds`], where Wine
//!   would fault.
//! - `CONTEXT` is a `[u64; 16]` in `CONTEXT` order (rax, rcx, rdx, rbx, rsp,
//!   rbp, rsi, rdi, r8 to r15). `KNONVOLATILE_CONTEXT_POINTERS` is modelled as
//!   one `Option<u64>` per register, holding the address the value was loaded
//!   from.
//! - C output pointers (`*frame_ret`, `*handler_ret`, `*data`,
//!   `*mach_frame_unwound`, and the new `Rip`) are fields of [`VirtualUnwind`].
//! - Jump targets in the epilog check are looked up only in the table passed
//!   in. Wine also searches the module list and dynamic tables through
//!   `RtlLookupFunctionEntry`, which is out of scope.
//! - A cyclic chain of entries is reported as [`UnwindError::ChainTooLong`].
//!   Wine loops forever in this case.
//! - Overflow in table bounds is reported as [`UnwindError::AddressOverflow`].
//!   Wine wraps silently.
//! - An epilog with an unknown terminating instruction is reported as
//!   [`UnwindError::InvalidEpilog`]. Wine returns silently. Epilog validation
//!   accepts only the terminators that the interpreter handles, so this error
//!   is defensive.
//! - [`UnwindInfo::read`] does not check the version. [`virtual_unwind`] checks
//!   it, as Wine does.
//!
//! # Out of scope
//! - ARM, ARM64 and ARM64EC unwinding: each needs its own CPU context and
//!   unwind-info format.
//! - Module lookup through the loader's module list, and the dynamic function
//!   table callbacks (`RtlInstallFunctionTableCallback`,
//!   `RtlAddGrowableFunctionTable`): they need the live process.
//! - Reading the real `CONTEXT`, the thread stack and the contents of XMM
//!   registers: they need live thread state. XMM saves are modelled as
//!   addresses only.
//! - `limit_low` and `limit_high`: Wine ignores them (a FIXME in the C code).
//! - `__C_specific_handler` and the `RtlVirtualUnwind` wrapper: these belong
//!   to exception dispatch, not to unwind data.

use std::fmt;

use crate::ntstatus::{NtStatus, STATUS_ACCESS_VIOLATION, STATUS_INVALID_PARAMETER};

/// `UNW_FLAG_NHANDLER` from `target/wine/include/winnt.h`: no exception handler.
pub const UNW_FLAG_NHANDLER: u32 = 0;
/// `UNW_FLAG_EHANDLER` from `target/wine/include/winnt.h`: exception handler.
pub const UNW_FLAG_EHANDLER: u32 = 1;
/// `UNW_FLAG_UHANDLER` from `target/wine/include/winnt.h`: termination handler.
pub const UNW_FLAG_UHANDLER: u32 = 2;
/// `UNW_FLAG_CHAININFO` from `target/wine/include/winnt.h`: chained entry.
pub const UNW_FLAG_CHAININFO: u32 = 4;

/// `STATUS_BAD_FUNCTION_TABLE` from `target/wine/include/ntstatus.h`. The crate's
/// `ntstatus` module does not define it yet.
const STATUS_BAD_FUNCTION_TABLE: NtStatus = 0xC000_00FFu32.cast_signed();

const RUNTIME_FUNCTION_SIZE: u64 = 12;
const RSP: u8 = 4;
const XMM_SIZE: usize = 16;

const UWOP_PUSH_NONVOL: u8 = 0;
const UWOP_ALLOC_LARGE: u8 = 1;
const UWOP_ALLOC_SMALL: u8 = 2;
const UWOP_SET_FPREG: u8 = 3;
const UWOP_SAVE_NONVOL: u8 = 4;
const UWOP_SAVE_NONVOL_FAR: u8 = 5;
const UWOP_EPILOG: u8 = 6;
const UWOP_SAVE_XMM128: u8 = 8;
const UWOP_SAVE_XMM128_FAR: u8 = 9;
const UWOP_PUSH_MACHFRAME: u8 = 10;

/// Failure of an unwinding step. Each variant maps to the NTSTATUS that Wine
/// reports, see [`UnwindError::status`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnwindError {
    /// A read of `len` bytes at `address` is not fully inside the memory window.
    OutOfBounds { address: u64, len: usize },
    /// The `UNWIND_INFO` version is neither 1 nor 2.
    UnsupportedVersion(u8),
    /// The chain of `RUNTIME_FUNCTION` entries is longer than the image. Such a
    /// chain must contain a cycle.
    ChainTooLong,
    /// A table bound computed from a base address and an RVA overflows 64 bits.
    AddressOverflow,
    /// A register number is outside `0..16`.
    InvalidRegister(u8),
    /// The epilog at `address` ends in an instruction the interpreter does not
    /// handle.
    InvalidEpilog { address: u64 },
}

impl UnwindError {
    /// Returns the NTSTATUS that Wine reports for this error.
    ///
    /// Out-of-bounds reads map to `STATUS_ACCESS_VIOLATION`, an invalid register
    /// number to `STATUS_INVALID_PARAMETER`, and malformed unwind data to
    /// `STATUS_BAD_FUNCTION_TABLE`.
    pub fn status(&self) -> NtStatus {
        match self {
            Self::OutOfBounds { .. } => STATUS_ACCESS_VIOLATION,
            Self::InvalidRegister(_) => STATUS_INVALID_PARAMETER,
            Self::UnsupportedVersion(_)
            | Self::ChainTooLong
            | Self::AddressOverflow
            | Self::InvalidEpilog { .. } => STATUS_BAD_FUNCTION_TABLE,
        }
    }
}

impl fmt::Display for UnwindError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfBounds { address, len } => {
                write!(
                    f,
                    "read of {len} bytes at {address:#x} is outside the memory window"
                )
            }
            Self::UnsupportedVersion(version) => {
                write!(f, "unsupported unwind info version {version}")
            }
            Self::ChainTooLong => f.write_str("chained runtime function entries form a cycle"),
            Self::AddressOverflow => f.write_str("function table bound overflows 64 bits"),
            Self::InvalidRegister(reg) => write!(f, "register number {reg} is out of range"),
            Self::InvalidEpilog { address } => {
                write!(
                    f,
                    "epilog at {address:#x} ends in an unsupported instruction"
                )
            }
        }
    }
}

impl std::error::Error for UnwindError {}

/// A window of memory that starts at `base`.
///
/// The window models the image or the stack. Reads outside the window fail with
/// [`UnwindError::OutOfBounds`] instead of faulting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memory<'a> {
    base: u64,
    bytes: &'a [u8],
}

impl<'a> Memory<'a> {
    /// Creates a window whose first byte is at `base`.
    pub fn new(base: u64, bytes: &'a [u8]) -> Self {
        Self { base, bytes }
    }

    /// Returns the address of the first byte.
    pub fn base(&self) -> u64 {
        self.base
    }

    /// Returns the number of bytes in the window.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Returns `true` if the window contains no bytes.
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Returns the `len` bytes that start at `address`.
    ///
    /// # Errors
    ///
    /// Returns [`UnwindError::OutOfBounds`] if the range is not fully inside the
    /// window, including when `address` is below the base.
    pub fn bytes(&self, address: u64, len: usize) -> Result<&'a [u8], UnwindError> {
        let outside = UnwindError::OutOfBounds { address, len };
        let offset = address.checked_sub(self.base).ok_or(outside)?;
        let start = usize::try_from(offset).map_err(|_| outside)?;
        let end = start.checked_add(len).ok_or(outside)?;
        let window: &'a [u8] = self.bytes;
        window.get(start..end).ok_or(outside)
    }

    /// Reads one byte at `address`.
    ///
    /// # Errors
    ///
    /// Returns [`UnwindError::OutOfBounds`] if the byte is outside the window.
    pub fn read_u8(&self, address: u64) -> Result<u8, UnwindError> {
        let [byte] = self.array::<1>(address)?;
        Ok(byte)
    }

    /// Reads a little-endian `u16` at `address`.
    ///
    /// # Errors
    ///
    /// Returns [`UnwindError::OutOfBounds`] if the value is not fully inside the
    /// window.
    pub fn read_u16(&self, address: u64) -> Result<u16, UnwindError> {
        Ok(u16::from_le_bytes(self.array(address)?))
    }

    /// Reads a little-endian `u32` at `address`.
    ///
    /// # Errors
    ///
    /// Returns [`UnwindError::OutOfBounds`] if the value is not fully inside the
    /// window.
    pub fn read_u32(&self, address: u64) -> Result<u32, UnwindError> {
        Ok(u32::from_le_bytes(self.array(address)?))
    }

    /// Reads a little-endian `u64` at `address`.
    ///
    /// # Errors
    ///
    /// Returns [`UnwindError::OutOfBounds`] if the value is not fully inside the
    /// window.
    pub fn read_u64(&self, address: u64) -> Result<u64, UnwindError> {
        Ok(u64::from_le_bytes(self.array(address)?))
    }

    fn array<const N: usize>(&self, address: u64) -> Result<[u8; N], UnwindError> {
        let window = self.bytes(address, N)?;
        <[u8; N]>::try_from(window).map_err(|_| UnwindError::OutOfBounds { address, len: N })
    }
}

/// A `RUNTIME_FUNCTION` entry. Addresses are RVAs relative to the image base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeFunction {
    /// RVA of the first byte of the function.
    pub begin_address: u32,
    /// RVA one past the last byte of the function.
    pub end_address: u32,
    /// RVA of the `UNWIND_INFO`. If bit 0 is set, the RVA with bit 0 cleared is
    /// the next `RUNTIME_FUNCTION` in a chain.
    pub unwind_data: u32,
}

impl RuntimeFunction {
    /// Reads a `RUNTIME_FUNCTION` at `address`.
    ///
    /// # Errors
    ///
    /// Returns [`UnwindError::OutOfBounds`] if the entry is not fully inside the
    /// image.
    pub fn read(memory: &Memory<'_>, address: u64) -> Result<Self, UnwindError> {
        Ok(Self {
            begin_address: memory.read_u32(address)?,
            end_address: memory.read_u32(address.wrapping_add(4))?,
            unwind_data: memory.read_u32(address.wrapping_add(8))?,
        })
    }

    /// Reads `count` consecutive `RUNTIME_FUNCTION` entries starting at `address`.
    ///
    /// # Errors
    ///
    /// Returns [`UnwindError::OutOfBounds`] if any entry is not fully inside the
    /// image.
    pub fn read_table(
        memory: &Memory<'_>,
        address: u64,
        count: u32,
    ) -> Result<Vec<Self>, UnwindError> {
        (0..count)
            .map(|index| {
                let offset = u64::from(index) * RUNTIME_FUNCTION_SIZE;
                Self::read(memory, address.wrapping_add(offset))
            })
            .collect()
    }
}

/// A sorted table of `RUNTIME_FUNCTION` entries for one image.
///
/// The table covers `[image.base(), end)`, where `end` is the image base plus
/// the end RVA of the last entry, as in `RtlAddFunctionTable`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionTable<'a> {
    image: Memory<'a>,
    end: u64,
    functions: Vec<RuntimeFunction>,
}

impl<'a> FunctionTable<'a> {
    /// Creates a table for `image` from `functions`, which must be sorted by
    /// `begin_address`. An empty table covers no addresses.
    ///
    /// # Errors
    ///
    /// Returns [`UnwindError::AddressOverflow`] if the base plus the end RVA of
    /// the last entry overflows 64 bits.
    pub fn new(image: Memory<'a>, functions: Vec<RuntimeFunction>) -> Result<Self, UnwindError> {
        let end = match functions.last() {
            Some(last) => image
                .base()
                .checked_add(u64::from(last.end_address))
                .ok_or(UnwindError::AddressOverflow)?,
            None => image.base(),
        };
        Ok(Self {
            image,
            end,
            functions,
        })
    }

    /// Returns the image that holds the unwind data.
    pub fn image(&self) -> Memory<'a> {
        self.image
    }

    /// Returns the image base address.
    pub fn base(&self) -> u64 {
        self.image.base()
    }

    /// Returns the end of the covered range, as an absolute address.
    pub fn end(&self) -> u64 {
        self.end
    }

    /// Finds the function that contains `pc`, following chained entries.
    ///
    /// Returns `None` if `pc` is outside `[base, end)` or in no entry. The search
    /// is a binary search over the sorted table, as `find_function_info` does.
    ///
    /// # Errors
    ///
    /// Returns [`UnwindError::OutOfBounds`] if a chained entry is outside the
    /// image, and [`UnwindError::ChainTooLong`] if the chain is cyclic.
    pub fn lookup(&self, pc: u64) -> Result<Option<RuntimeFunction>, UnwindError> {
        let base = self.base();
        if !(base..self.end).contains(&pc) {
            return Ok(None);
        }
        let mut low = 0;
        let mut high = self.functions.len();
        while low < high {
            let pos = (low + high - 1) / 2;
            // `pos < high <= len`, so this always succeeds. The fallback keeps the
            // function free of panics without adding a dead error variant.
            let Some(function) = self.functions.get(pos).copied() else {
                return Ok(None);
            };
            let begin = base.wrapping_add(u64::from(function.begin_address));
            let finish = base.wrapping_add(u64::from(function.end_address));
            if pc < begin {
                high = pos;
            } else if pc >= finish {
                low = pos + 1;
            } else {
                return resolve_chain(&self.image, function).map(Some);
            }
        }
        Ok(None)
    }
}

/// Decoded `UNWIND_INFO` header. The unwind codes and the handler data are read
/// on demand with [`UnwindInfo::slot`], [`UnwindInfo::code`] and
/// [`UnwindInfo::handler_data_address`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnwindInfo {
    /// Address of the `UNWIND_INFO` structure.
    pub address: u64,
    /// Format version, from the low 3 bits of the first byte.
    pub version: u8,
    /// `UNW_FLAG_*` bits, from the high 5 bits of the first byte.
    pub flags: u8,
    /// Size of the prolog in bytes.
    pub prolog: u8,
    /// Number of unwind code slots. A slot is two bytes.
    pub count: u8,
    /// Frame register, or 0 if there is none.
    pub frame_reg: u8,
    /// Frame offset, in units of 16 bytes.
    pub frame_offset: u8,
}

impl UnwindInfo {
    /// Reads the four-byte `UNWIND_INFO` header at `address`. The version is not
    /// checked here.
    ///
    /// # Errors
    ///
    /// Returns [`UnwindError::OutOfBounds`] if the header is outside the image.
    pub fn read(memory: &Memory<'_>, address: u64) -> Result<Self, UnwindError> {
        let [version_flags, prolog, count, frame] = memory.array::<4>(address)?;
        Ok(Self {
            address,
            version: version_flags & 7,
            flags: version_flags >> 3,
            prolog,
            count,
            frame_reg: frame & 0xF,
            frame_offset: frame >> 4,
        })
    }

    /// Returns the address of the handler data. It follows the unwind codes,
    /// padded to an even slot count. A chained entry is stored here too.
    pub fn handler_data_address(&self) -> u64 {
        let slots = (u64::from(self.count) + 1) & !1;
        self.address.wrapping_add(4 + 2 * slots)
    }

    fn slot_address(&self, index: u32) -> u64 {
        self.address.wrapping_add(4 + 2 * u64::from(index))
    }

    fn has_flag(&self, flag: u32) -> bool {
        (u32::from(self.flags) & flag) != 0
    }

    /// Reads the two-byte unwind slot at `index`. The caller must keep `index`
    /// below `count`.
    ///
    /// # Errors
    ///
    /// Returns [`UnwindError::OutOfBounds`] if the slot is outside the image.
    pub fn slot(&self, memory: &Memory<'_>, index: u32) -> Result<UnwindSlot, UnwindError> {
        let [offset, opcode] = memory.array::<2>(self.slot_address(index))?;
        Ok(UnwindSlot {
            offset,
            code: opcode & 0xF,
            info: opcode >> 4,
        })
    }

    /// Decodes the unwind code that starts at slot `index`, including its
    /// operand slots. The caller must keep `index` below `count`.
    ///
    /// # Errors
    ///
    /// Returns [`UnwindError::OutOfBounds`] if the code or its operands are
    /// outside the image.
    pub fn code(&self, memory: &Memory<'_>, index: u32) -> Result<UnwindCode, UnwindError> {
        let slot = self.slot(memory, index)?;
        let operand = self.slot_address(index + 1);
        let op = match slot.code {
            UWOP_PUSH_NONVOL => UnwindOp::PushNonvol { reg: slot.info },
            UWOP_ALLOC_LARGE if slot.info != 0 => UnwindOp::AllocLarge {
                size: memory.read_u32(operand)?,
            },
            UWOP_ALLOC_LARGE => UnwindOp::AllocLarge {
                size: u32::from(memory.read_u16(operand)?) * 8,
            },
            UWOP_ALLOC_SMALL => UnwindOp::AllocSmall {
                size: (u32::from(slot.info) + 1) * 8,
            },
            UWOP_SET_FPREG => UnwindOp::SetFpreg,
            UWOP_SAVE_NONVOL => UnwindOp::SaveNonvol {
                reg: slot.info,
                offset: u32::from(memory.read_u16(operand)?) * 8,
            },
            UWOP_SAVE_NONVOL_FAR => UnwindOp::SaveNonvol {
                reg: slot.info,
                offset: memory.read_u32(operand)?,
            },
            UWOP_SAVE_XMM128 => UnwindOp::SaveXmm128 {
                xmm: slot.info,
                offset: u32::from(memory.read_u16(operand)?) * 16,
            },
            UWOP_SAVE_XMM128_FAR => UnwindOp::SaveXmm128 {
                xmm: slot.info,
                offset: memory.read_u32(operand)?,
            },
            UWOP_EPILOG => UnwindOp::Epilog,
            UWOP_PUSH_MACHFRAME => UnwindOp::PushMachframe {
                error_code: slot.info != 0,
            },
            other => UnwindOp::Unknown { code: other },
        };
        Ok(UnwindCode {
            index,
            offset: slot.offset,
            slots: slot.slot_count(),
            op,
        })
    }

    /// Decodes every unwind code in order, skipping operand slots.
    ///
    /// # Errors
    ///
    /// Returns [`UnwindError::OutOfBounds`] if a code or operand is outside the
    /// image.
    pub fn codes(&self, memory: &Memory<'_>) -> Result<Vec<UnwindCode>, UnwindError> {
        let mut decoded = Vec::new();
        let mut index: u32 = 0;
        while index < u32::from(self.count) {
            let code = self.code(memory, index)?;
            index += u32::from(code.slots);
            decoded.push(code);
        }
        Ok(decoded)
    }
}

/// One raw two-byte unwind slot: the code offset, the opcode and its info nibble.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnwindSlot {
    /// Offset of the instruction from the function start.
    pub offset: u8,
    /// Low nibble of the opcode byte, the `UWOP_*` code.
    pub code: u8,
    /// High nibble of the opcode byte, the operation info.
    pub info: u8,
}

impl UnwindSlot {
    /// Returns the number of slots the operation occupies, including operands.
    /// This mirrors `get_opcode_size` in `unwind.c`.
    pub fn slot_count(&self) -> u8 {
        match self.code {
            UWOP_ALLOC_LARGE => 2 + u8::from(self.info != 0),
            UWOP_SAVE_NONVOL | UWOP_SAVE_XMM128 | UWOP_EPILOG => 2,
            UWOP_SAVE_NONVOL_FAR | UWOP_SAVE_XMM128_FAR => 3,
            _ => 1,
        }
    }
}

/// A decoded unwind operation with its operands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnwindOp {
    /// `UWOP_PUSH_NONVOL`: the register was pushed.
    PushNonvol { reg: u8 },
    /// `UWOP_ALLOC_LARGE`: the stack was reduced by `size` bytes.
    AllocLarge { size: u32 },
    /// `UWOP_ALLOC_SMALL`: the stack was reduced by `size` bytes.
    AllocSmall { size: u32 },
    /// `UWOP_SET_FPREG`: the frame register was set to the frame address.
    SetFpreg,
    /// `UWOP_SAVE_NONVOL` and `UWOP_SAVE_NONVOL_FAR`: the register was saved at
    /// `frame + offset`.
    SaveNonvol { reg: u8, offset: u32 },
    /// `UWOP_SAVE_XMM128` and `UWOP_SAVE_XMM128_FAR`: the XMM register was saved
    /// at `frame + offset`.
    SaveXmm128 { xmm: u8, offset: u32 },
    /// `UWOP_EPILOG`. It has no effect when unwinding.
    Epilog,
    /// `UWOP_PUSH_MACHFRAME`: a machine frame was pushed by the CPU.
    PushMachframe { error_code: bool },
    /// An opcode that Wine does not handle.
    Unknown { code: u8 },
}

/// A decoded unwind code with its position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnwindCode {
    /// Index of the code's first slot in the `UNWIND_INFO` array.
    pub index: u32,
    /// Offset of the instruction from the function start.
    pub offset: u8,
    /// Number of slots the code occupies.
    pub slots: u8,
    /// The decoded operation.
    pub op: UnwindOp,
}

/// Register state after unwinding one frame, as `RtlVirtualUnwind2` reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VirtualUnwind {
    /// Register values after unwinding, in `CONTEXT` order.
    pub gpr: [u64; 16],
    /// Return address of the caller.
    pub rip: u64,
    /// Frame address reported to the caller.
    pub frame: u64,
    /// For each register restored from the stack, the address it was loaded
    /// from.
    pub integer_saved: [Option<u64>; 16],
    /// For each XMM register saved on the stack, the address it was saved at.
    /// The contents are not copied.
    pub float_saved: [Option<u64>; 16],
    /// Address of the exception or termination handler, if one applies.
    pub handler: Option<u64>,
    /// Address of the handler's data, if a handler applies.
    pub handler_data: Option<u64>,
    /// `true` if a machine frame was unwound. The return address then comes from
    /// the machine frame, not from the stack top.
    pub machine_frame: bool,
}

/// Unwinds one frame, as `RtlVirtualUnwind2` does on x86-64.
///
/// `kind` is the `UNW_FLAG_*` mask of handler kinds the caller wants. `pc` is
/// the instruction address in the frame. `gpr` holds the register values at
/// that point, in `CONTEXT` order. `function` is the entry that contains `pc`,
/// or `None` for a leaf function, whose return address is on top of the stack.
///
/// # Errors
///
/// Returns [`UnwindError::UnsupportedVersion`] for an unwind-info version other
/// than 1 or 2. Returns [`UnwindError::OutOfBounds`] for any read outside
/// `table.image()` or `stack`, [`UnwindError::ChainTooLong`] for a cyclic chain,
/// and [`UnwindError::AddressOverflow`] for an overflowing table bound.
pub fn virtual_unwind(
    kind: u32,
    table: &FunctionTable<'_>,
    function: Option<RuntimeFunction>,
    pc: u64,
    gpr: [u64; 16],
    stack: &Memory<'_>,
) -> Result<VirtualUnwind, UnwindError> {
    let image = table.image();
    let mut regs = Registers::new(gpr);
    let mut frame = regs.rsp()?;
    let mut frame_ret = frame;

    let Some(first) = function else {
        let rip = regs.pop(stack)?;
        return Ok(regs.into_unwind(rip, frame_ret));
    };

    let mut entry = first;
    let mut chained = false;
    let mut hops = 0;
    let mut machine_rip: Option<u64> = None;
    let (last_info, last_prolog) = loop {
        let info = UnwindInfo::read(&image, rva_address(&image, entry.unwind_data))?;
        if info.version != 1 && info.version != 2 {
            return Err(UnwindError::UnsupportedVersion(info.version));
        }
        if info.frame_reg != 0 {
            frame = regs
                .read_gpr(info.frame_reg)?
                .wrapping_sub(u64::from(info.frame_offset) * 16);
        }

        let begin = rva_address(&image, entry.begin_address);
        let prolog_delta = pc.wrapping_sub(begin);
        let prolog_offset = (prolog_delta < u64::from(info.prolog)).then_some(prolog_delta);

        if prolog_offset.is_none()
            && !chained
            && info.count != 0
            && is_inside_epilog(table, entry, pc)?
        {
            let rip = interpret_epilog(&image, stack, &mut regs, pc)?;
            let epilog_frame = if info.frame_reg != 0 {
                regs.rsp()?.wrapping_sub(8)
            } else {
                frame
            };
            return Ok(regs.into_unwind(rip, epilog_frame));
        }

        let mut index: u32 = 0;
        while index < u32::from(info.count) {
            let slot = info.slot(&image, index)?;
            let step = u32::from(slot.slot_count());
            // Operations for instructions after `pc` in the prolog are undone
            // by not running them. Their operands are not read either.
            let skipped = prolog_offset.is_some_and(|offset| offset < u64::from(slot.offset));
            if !skipped {
                let code = info.code(&image, index)?;
                match code.op {
                    UnwindOp::PushNonvol { reg } => {
                        let address = regs.rsp()?;
                        regs.load_int(stack, reg, address)?;
                        regs.add_rsp(8)?;
                    }
                    UnwindOp::AllocLarge { size } | UnwindOp::AllocSmall { size } => {
                        regs.add_rsp(u64::from(size))?;
                    }
                    UnwindOp::SetFpreg => {
                        regs.set_rsp(frame)?;
                        frame_ret = frame;
                    }
                    UnwindOp::SaveNonvol { reg, offset } => {
                        regs.load_int(stack, reg, frame.wrapping_add(u64::from(offset)))?;
                    }
                    UnwindOp::SaveXmm128 { xmm, offset } => {
                        regs.save_float(stack, xmm, frame.wrapping_add(u64::from(offset)))?;
                    }
                    UnwindOp::PushMachframe { error_code } => {
                        let is_last = index + step >= u32::from(info.count);
                        if !info.has_flag(UNW_FLAG_CHAININFO) && is_last {
                            if error_code {
                                regs.add_rsp(8)?;
                            }
                            let rsp = regs.rsp()?;
                            machine_rip = Some(stack.read_u64(rsp)?);
                            regs.set_rsp(stack.read_u64(rsp.wrapping_add(24))?)?;
                        }
                    }
                    UnwindOp::Epilog | UnwindOp::Unknown { .. } => {}
                }
            }
            index += step;
        }

        if !info.has_flag(UNW_FLAG_CHAININFO) {
            break (info, prolog_offset);
        }
        let next = RuntimeFunction::read(&image, info.handler_data_address())?;
        count_hop(&mut hops, &image)?;
        entry = next;
        chained = true;
    };

    let rip = match machine_rip {
        Some(value) => value,
        None => regs.pop(stack)?,
    };

    let (handler, handler_data) = if last_info.has_flag(kind) && last_prolog.is_none() {
        let data = last_info.handler_data_address();
        let handler_rva = image.read_u32(data)?;
        (
            Some(rva_address(&image, handler_rva)),
            Some(data.wrapping_add(4)),
        )
    } else {
        (None, None)
    };

    Ok(VirtualUnwind {
        handler,
        handler_data,
        machine_frame: machine_rip.is_some(),
        ..regs.into_unwind(rip, frame_ret)
    })
}

fn rva_address(image: &Memory<'_>, rva: u32) -> u64 {
    image.base().wrapping_add(u64::from(rva))
}

fn count_hop(hops: &mut usize, image: &Memory<'_>) -> Result<(), UnwindError> {
    *hops += 1;
    // Each hop reads an entry inside the image, so a walk longer than the image
    // must revisit an entry. Such a walk never ends.
    if *hops > image.len() {
        return Err(UnwindError::ChainTooLong);
    }
    Ok(())
}

fn resolve_chain(
    image: &Memory<'_>,
    function: RuntimeFunction,
) -> Result<RuntimeFunction, UnwindError> {
    let mut current = function;
    let mut hops = 0;
    while current.unwind_data & 1 != 0 {
        current = RuntimeFunction::read(image, rva_address(image, current.unwind_data & !1))?;
        count_hop(&mut hops, image)?;
    }
    Ok(current)
}

/// Returns the start address of the outermost function of a chain. Mirrors
/// `get_main_function_start`.
fn main_function_start(image: &Memory<'_>, function: RuntimeFunction) -> Result<u64, UnwindError> {
    let mut current = function;
    let mut hops = 0;
    while current.unwind_data != 0 {
        let info = UnwindInfo::read(image, rva_address(image, current.unwind_data))?;
        if !info.has_flag(UNW_FLAG_CHAININFO) {
            break;
        }
        current = RuntimeFunction::read(image, info.handler_data_address())?;
        count_hop(&mut hops, image)?;
    }
    Ok(rva_address(image, current.begin_address))
}

fn is_address_in_function(
    table: &FunctionTable<'_>,
    function: RuntimeFunction,
    address: u64,
) -> Result<bool, UnwindError> {
    // Signed, as in C: an address below the image base is not in the function.
    let rva = address.wrapping_sub(table.base()).cast_signed();
    if (i64::from(function.begin_address)..i64::from(function.end_address)).contains(&rva) {
        return Ok(true);
    }
    let image = table.image();
    match table.lookup(address)? {
        None => Ok(false),
        Some(found) => {
            Ok(main_function_start(&image, found)? == main_function_start(&image, function)?)
        }
    }
}

/// Advances `pc` past an optional REX prefix. Returns the REX low nibble, or 0 if
/// there is no prefix.
fn take_rex(code: &Memory<'_>, pc: &mut u64) -> Result<u8, UnwindError> {
    let byte = code.read_u8(*pc)?;
    if (byte & 0xF0) == 0x40 {
        *pc = pc.wrapping_add(1);
        Ok(byte & 0xF)
    } else {
        Ok(0)
    }
}

/// Returns `true` if `start` is the start of an epilog. Mirrors
/// `is_inside_epilog`. The reads happen in the same order as in C, so a read
/// outside the image fails at the same point.
fn is_inside_epilog(
    table: &FunctionTable<'_>,
    function: RuntimeFunction,
    start: u64,
) -> Result<bool, UnwindError> {
    let code = table.image();
    let mut pc = start;

    // A stack adjustment or `lea` into %rsp may come first, with a REX.W prefix.
    let first = code.read_u8(pc)?;
    if (first & 0xF8) == 0x48 {
        match code.read_u8(pc.wrapping_add(1))? {
            0x81 => {
                // add $nnnn,%rsp
                if first == 0x48 && code.read_u8(pc.wrapping_add(2))? == 0xC4 {
                    pc = pc.wrapping_add(7);
                } else {
                    return Ok(false);
                }
            }
            0x83 => {
                // add $n,%rsp
                if first == 0x48 && code.read_u8(pc.wrapping_add(2))? == 0xC4 {
                    pc = pc.wrapping_add(4);
                } else {
                    return Ok(false);
                }
            }
            0x8D => {
                // lea n(reg),%rsp. REX.R and REX.X must be clear.
                if (first & 0x06) != 0 {
                    return Ok(false);
                }
                let modrm = code.read_u8(pc.wrapping_add(2))?;
                if ((modrm >> 3) & 7) != 4 {
                    return Ok(false);
                }
                // A SIB byte is not allowed.
                if (modrm & 7) == 4 {
                    return Ok(false);
                }
                match modrm >> 6 {
                    1 => pc = pc.wrapping_add(4),
                    2 => pc = pc.wrapping_add(7),
                    _ => return Ok(false),
                }
            }
            _ => {}
        }
    }

    loop {
        let rex = take_rex(&code, &mut pc)?;
        match code.read_u8(pc)? {
            0x58..=0x5F => pc = pc.wrapping_add(1),
            0xC2 | 0xC3 => return Ok(true),
            0xE9 => {
                let displacement = code.read_u32(pc.wrapping_add(1))?;
                pc = pc
                    .wrapping_add(5)
                    .wrapping_add_signed(i64::from(displacement.cast_signed()));
                return Ok(!is_address_in_function(table, function, pc)?);
            }
            0xEB => {
                let displacement = code.read_u8(pc.wrapping_add(1))?;
                pc = pc
                    .wrapping_add(2)
                    .wrapping_add_signed(i64::from(displacement.cast_signed()));
                return Ok(!is_address_in_function(table, function, pc)?);
            }
            0xF3 => return Ok(code.read_u8(pc.wrapping_add(1))? == 0xC3),
            0xFF => {
                // Indirect `jmp`. Only no REX prefix or REX.W is accepted.
                if rex != 0 && rex != 8 {
                    return Ok(false);
                }
                let modrm = code.read_u8(pc.wrapping_add(1))?;
                return Ok(modrm == 0x25 || (rex != 0 && ((modrm >> 3) & 7) == 4));
            }
            _ => return Ok(false),
        }
    }
}

/// Runs an epilog that `is_inside_epilog` accepted and returns the return
/// address. Mirrors `interpret_epilog`.
fn interpret_epilog(
    code: &Memory<'_>,
    stack: &Memory<'_>,
    regs: &mut Registers,
    start: u64,
) -> Result<u64, UnwindError> {
    let mut pc = start;
    loop {
        let rex = take_rex(code, &mut pc)?;
        let op = code.read_u8(pc)?;
        match op {
            0x58..=0x5F => {
                let reg = (op & 7) + (rex & 1) * 8;
                let address = regs.rsp()?;
                regs.load_int(stack, reg, address)?;
                regs.add_rsp(8)?;
                pc = pc.wrapping_add(1);
            }
            0x81 => {
                let displacement = code.read_u32(pc.wrapping_add(2))?;
                regs.add_rsp_signed(i64::from(displacement.cast_signed()))?;
                pc = pc.wrapping_add(6);
            }
            0x83 => {
                let displacement = code.read_u8(pc.wrapping_add(2))?;
                regs.add_rsp_signed(i64::from(displacement.cast_signed()))?;
                pc = pc.wrapping_add(3);
            }
            0x8D => {
                let modrm = code.read_u8(pc.wrapping_add(1))?;
                let base_reg = (modrm & 7) + (rex & 1) * 8;
                let base_value = regs.read_gpr(base_reg)?;
                if modrm >> 6 == 1 {
                    let disp8 = code.read_u8(pc.wrapping_add(2))?;
                    regs.set_rsp(base_value.wrapping_add_signed(i64::from(disp8.cast_signed())))?;
                    pc = pc.wrapping_add(3);
                } else {
                    let disp32 = code.read_u32(pc.wrapping_add(2))?;
                    regs.set_rsp(base_value.wrapping_add_signed(i64::from(disp32.cast_signed())))?;
                    pc = pc.wrapping_add(6);
                }
            }
            0xC2 => {
                let imm = code.read_u16(pc.wrapping_add(1))?;
                let rip = regs.pop(stack)?;
                regs.add_rsp(u64::from(imm))?;
                return Ok(rip);
            }
            0xE9 | 0xEB | 0xC3 | 0xF3 | 0xFF => return regs.pop(stack),
            _ => return Err(UnwindError::InvalidEpilog { address: pc }),
        }
    }
}

fn register_mut<T>(entries: &mut [T; 16], reg: u8) -> Result<&mut T, UnwindError> {
    entries
        .get_mut(usize::from(reg))
        .ok_or(UnwindError::InvalidRegister(reg))
}

/// Register state while unwinding. Mirrors `CONTEXT` and the
/// `KNONVOLATILE_CONTEXT_POINTERS` output.
struct Registers {
    gpr: [u64; 16],
    integer_saved: [Option<u64>; 16],
    float_saved: [Option<u64>; 16],
}

impl Registers {
    fn new(gpr: [u64; 16]) -> Self {
        Self {
            gpr,
            integer_saved: [None; 16],
            float_saved: [None; 16],
        }
    }

    fn into_unwind(self, rip: u64, frame: u64) -> VirtualUnwind {
        VirtualUnwind {
            gpr: self.gpr,
            rip,
            frame,
            integer_saved: self.integer_saved,
            float_saved: self.float_saved,
            handler: None,
            handler_data: None,
            machine_frame: false,
        }
    }

    fn read_gpr(&self, reg: u8) -> Result<u64, UnwindError> {
        self.gpr
            .get(usize::from(reg))
            .copied()
            .ok_or(UnwindError::InvalidRegister(reg))
    }

    fn rsp(&self) -> Result<u64, UnwindError> {
        self.read_gpr(RSP)
    }

    fn set_rsp(&mut self, value: u64) -> Result<(), UnwindError> {
        *register_mut(&mut self.gpr, RSP)? = value;
        Ok(())
    }

    fn add_rsp(&mut self, delta: u64) -> Result<(), UnwindError> {
        let current = self.rsp()?;
        self.set_rsp(current.wrapping_add(delta))
    }

    fn add_rsp_signed(&mut self, delta: i64) -> Result<(), UnwindError> {
        let current = self.rsp()?;
        self.set_rsp(current.wrapping_add_signed(delta))
    }

    fn pop(&mut self, stack: &Memory<'_>) -> Result<u64, UnwindError> {
        let value = stack.read_u64(self.rsp()?)?;
        self.add_rsp(8)?;
        Ok(value)
    }

    fn load_int(&mut self, stack: &Memory<'_>, reg: u8, address: u64) -> Result<(), UnwindError> {
        let value = stack.read_u64(address)?;
        *register_mut(&mut self.gpr, reg)? = value;
        *register_mut(&mut self.integer_saved, reg)? = Some(address);
        Ok(())
    }

    fn save_float(&mut self, stack: &Memory<'_>, xmm: u8, address: u64) -> Result<(), UnwindError> {
        // Wine copies the 16 bytes with memcpy, so the address must be readable.
        // The contents are not modelled.
        stack.bytes(address, XMM_SIZE)?;
        *register_mut(&mut self.float_saved, xmm)? = Some(address);
        Ok(())
    }
}
