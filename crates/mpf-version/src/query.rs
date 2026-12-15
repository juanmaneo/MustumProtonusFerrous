//! `VerQueryValueW` over 32-bit (wide-key) version blocks, from
//! `dlls/kernelbase/version.c`. 16-bit NE blocks are handled by
//! [`query_value_w_ne`]. Keys match ASCII letters case-insensitively, like
//! Wine 11.22's ntdll `_wcsnicmp` imported by kernelbase; other UTF-16 units
//! compare exactly, independently of the CRT locale. Every read is bounds-checked,
//! and a node outside the block fails the query instead of reading past it.

const KEY_OFFSET: usize = 6;

/// Where a queried value sits inside the block, as Wine reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VersionValue {
    /// Byte offset of the value within the block.
    pub offset: usize,
    /// `wValueLength`: characters for text values, bytes for binary ones.
    pub len: u16,
    /// Whether the node is text (`wType != 0`).
    pub is_text: bool,
}

/// A `VerQueryValueA` value copied into owned storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionValueA {
    /// The value bytes. Text values are converted to the active ANSI code page;
    /// binary and NE values are returned unchanged.
    pub bytes: Vec<u8>,
    /// The length returned through `puLen`, in bytes for the A export.
    pub len: usize,
    /// Whether the queried value is text in a PE version block.
    pub is_text: bool,
}

/// Code-page conversions used by the safe `VerQueryValueA` projection.
///
/// Wine uses `CP_ACP` for both conversions. Inputs exclude a path terminator;
/// text-value input contains exactly `wValueLength` UTF-16 code units and can
/// therefore include its terminating NUL.
pub trait VersionQueryAnsiCodec {
    fn ansi_to_wide(&self, text: &[u8]) -> Option<Vec<u16>>;
    fn wide_to_ansi(&self, text: &[u16]) -> Option<Vec<u8>>;
}

#[derive(Debug, Clone, Copy)]
struct Node {
    offset: usize,
    w_length: usize,
    w_value_length: u16,
    w_type: u16,
}

fn unit(block: &[u8], at: usize) -> Option<u16> {
    let bytes = block.get(at..)?.get(..2)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

pub(crate) fn align4(n: usize) -> usize {
    (n + 3) & !3
}

/// Wine 11.22 ntdll/wcstring.c `_wcsnicmp` folds only ASCII A-Z.
fn fold(unit: u16) -> u16 {
    if (u16::from(b'A')..=u16::from(b'Z')).contains(&unit) {
        unit + 32
    } else {
        unit
    }
}

/// ASCII case-insensitive equality, matching `wcsicmp` for ASCII text.
fn eq_ignore_ascii_case(a: &[u16], b: &[u16]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(&x, &y)| fold(x) == fold(y))
}

impl Node {
    fn read(block: &[u8], offset: usize) -> Option<Node> {
        let w_length = usize::from(unit(block, offset)?);
        let w_value_length = unit(block, offset + 2)?;
        let w_type = unit(block, offset + 4)?;
        if w_length < KEY_OFFSET || offset.checked_add(w_length)? > block.len() {
            return None;
        }
        Some(Node {
            offset,
            w_length,
            w_value_length,
            w_type,
        })
    }

    fn end(&self) -> usize {
        self.offset + self.w_length
    }

    fn next(&self) -> usize {
        self.offset + align4(self.w_length)
    }

    /// Byte offset of the key's terminating NUL, which must lie inside the node.
    fn key_nul(&self, block: &[u8]) -> Option<usize> {
        let mut at = self.offset + KEY_OFFSET;
        let bounded = block.get(..self.end())?;
        while unit(bounded, at)? != 0 {
            at += 2;
        }
        Some(at)
    }

    /// `VersionInfo32_Value`: the value follows the key, DWORD-aligned relative to the node.
    fn value_offset(&self, nul: usize) -> usize {
        self.offset + align4(nul + 2 - self.offset)
    }

    fn value_len(&self) -> usize {
        usize::from(self.w_value_length) * if self.w_type != 0 { 2 } else { 1 }
    }

    /// `VersionInfo32_Children`: the children follow the value, scaled by `wType`.
    fn children_offset(&self, block: &[u8]) -> Option<usize> {
        Some(self.value_offset(self.key_nul(block)?) + align4(self.value_len()))
    }

    fn key_matches(&self, block: &[u8], key: &[u16], nul: usize) -> bool {
        if key.len() != (nul - self.offset - KEY_OFFSET) / 2 {
            return false;
        }
        key.iter().enumerate().all(|(i, &wanted)| {
            unit(block, self.offset + KEY_OFFSET + 2 * i)
                .is_some_and(|actual| fold(actual) == fold(wanted))
        })
    }

    /// `VersionInfo32_FindChild`: the first child whose key equals `key`.
    fn find_child(&self, block: &[u8], key: &[u16]) -> Option<Node> {
        let mut at = self.children_offset(block)?;
        while at < self.end() {
            let child = Node::read(block.get(..self.end())?, at)?;
            let nul = child.key_nul(block)?;
            if child.key_matches(block, key, nul) {
                return Some(child);
            }
            at = child.next();
        }
        None
    }

    /// `VersionInfo32_QueryValue`'s return step: an empty value points at the key's NUL.
    fn value(&self, block: &[u8]) -> Option<VersionValue> {
        let nul = self.key_nul(block)?;
        let aligned = self.value_offset(nul);
        if self.w_value_length != 0 && aligned + self.value_len() > self.end() {
            return None;
        }
        let offset = if aligned >= self.end() { nul } else { aligned };
        Some(VersionValue {
            offset,
            len: self.w_value_length,
            is_text: self.w_type != 0,
        })
    }
}

/// Queries a 32-bit PE version block using ASCII-insensitive key matching.
///
/// The path ends at the first NUL, and empty components are skipped. Returns `None` for a missing component or
/// malformed node. Unlike Wine, this rejects values or children extending beyond
/// their enclosing node. Like Wine's ntdll comparator, non-ASCII UTF-16 units are
/// compared exactly. NE blocks use [`query_value_w_ne`] instead.
pub fn query_value_w(block: &[u8], sub_block: &[u16]) -> Option<VersionValue> {
    let mut node = Node::read(block, 0)?;
    let path_len = sub_block
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(sub_block.len());
    for component in sub_block[..path_len]
        .split(|&unit| unit == u16::from(b'\\'))
        .filter(|component| !component.is_empty())
    {
        node = node.find_child(block, component)?;
    }
    node.value(block)
}

/// A `VerQueryValueW` value over a 16-bit NE block, copied into owned storage.
///
/// Wine converts the value to wide characters for every path except `\` and
/// `\VarFileInfo\Translation`, which it returns as raw ANSI bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NeValueW {
    /// The value converted to UTF-16, including the terminating NUL.
    Wide(Vec<u16>),
    /// The value left as raw ANSI bytes.
    Raw(Vec<u8>),
}

impl NeValueW {
    /// The length Wine reports through `puLen`: wide characters for `Wide`
    /// (including the NUL), bytes for `Raw`.
    pub fn len(&self) -> usize {
        match self {
            NeValueW::Wide(units) => units.len(),
            NeValueW::Raw(bytes) => bytes.len(),
        }
    }

    /// Whether the value is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The wide spelling of `\VarFileInfo\Translation`, compared case-insensitively.
const TRANSLATION_PATH: &[u16] = &[
    b'\\' as u16,
    b'V' as u16,
    b'a' as u16,
    b'r' as u16,
    b'F' as u16,
    b'i' as u16,
    b'l' as u16,
    b'e' as u16,
    b'I' as u16,
    b'n' as u16,
    b'f' as u16,
    b'o' as u16,
    b'\\' as u16,
    b'T' as u16,
    b'r' as u16,
    b'a' as u16,
    b'n' as u16,
    b's' as u16,
    b'l' as u16,
    b'a' as u16,
    b't' as u16,
    b'i' as u16,
    b'o' as u16,
    b'n' as u16,
];

/// Queries a 16-bit NE block for `VerQueryValueW`.
///
/// The wide path is converted to the active ANSI code page, the block is walked,
/// and the value is converted back to wide unless the path is `\` or
/// `\VarFileInfo\Translation`. Wine's scratch conversion capacity is applied:
/// a successful lookup can return an empty `Wide` when conversion does not fit.
/// Scratch pointers and writes are not modeled; the value must terminate with
/// a NUL inside the block.
pub fn query_value_w_ne(
    block: &[u8],
    sub_block: &[u16],
    codec: &impl VersionQueryAnsiCodec,
) -> Option<NeValueW> {
    let path_len = sub_block
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(sub_block.len());
    let path = &sub_block[..path_len];
    let ansi_path = codec.wide_to_ansi(path)?;
    let value = crate::ne::query_ne_block(block, &ansi_path)?;
    let offset = value.offset;
    let is_root = path.is_empty() || path == [u16::from(b'\\')];
    if is_root || eq_ignore_ascii_case(path, TRANSLATION_PATH) {
        let bytes = block
            .get(offset..offset.checked_add(usize::from(value.len))?)?
            .to_vec();
        return Some(NeValueW::Raw(bytes));
    }
    let tail = block.get(offset..)?;
    let nul = tail.iter().position(|&byte| byte == 0)?;
    let mut units = codec.ansi_to_wide(&tail[..nul])?;
    units.push(0);

    // Wine's DWORD max wraps for small blocks, and pos is a byte offset
    // subtracted from a WCHAR count (kernelbase/version.c:1212-1217).
    let root_len = u32::from(unit(block, 0)?);
    let scratch_bytes = root_len
        .wrapping_sub(52)
        .wrapping_mul(4)
        .wrapping_sub(root_len);
    let capacity = (scratch_bytes / 2).wrapping_sub(u32::try_from(offset).ok()?) as i32;
    // Zero capacity is a size-only MultiByteToWideChar call, not a failure.
    if capacity < 0 || (capacity > 0 && units.len() > capacity as usize) {
        units.clear();
    }
    Some(NeValueW::Wide(units))
}

/// Safely projects `VerQueryValueA` for a PE or NE version block.
///
/// PE paths are converted from the active ANSI code page to UTF-16, and text
/// values are converted back to ANSI as Wine does. Binary PE values and NE
/// values remain byte-for-byte unchanged. The returned owned bytes model the
/// data and length, but not Wine's in-place scratch storage and pointer result.
pub fn query_value_a(
    block: &[u8],
    sub_block: &[u8],
    codec: &impl VersionQueryAnsiCodec,
) -> Option<VersionValueA> {
    let path_len = sub_block
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(sub_block.len());
    let path = &sub_block[..path_len];

    if block
        .get(4)
        .is_some_and(|&first_key_byte| first_key_byte >= b' ')
    {
        let value = crate::ne::query_ne_block(block, path)?;
        let len = usize::from(value.len);
        let bytes = if len == 0 {
            Vec::new()
        } else {
            block
                .get(value.offset..value.offset.checked_add(len)?)?
                .to_vec()
        };
        return Some(VersionValueA {
            len: bytes.len(),
            bytes,
            is_text: false,
        });
    }

    let wide_path = codec.ansi_to_wide(path)?;
    let value = query_value_w(block, &wide_path)?;
    let source_len = usize::from(value.len);
    let source_bytes = source_len.checked_mul(if value.is_text { 2 } else { 1 })?;
    let bytes = if source_bytes == 0 {
        Vec::new()
    } else {
        block
            .get(value.offset..value.offset.checked_add(source_bytes)?)?
            .to_vec()
    };
    let bytes = if value.is_text {
        let (pairs, _) = bytes.as_chunks::<2>();
        let wide_value = pairs
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect::<Vec<_>>();
        let mut converted = codec.wide_to_ansi(&wide_value)?;
        // Wine bounds PE conversion by root wLength - pos, not backing storage.
        // Conversion failure leaves the lookup successful with a zero length.
        let capacity = usize::from(unit(block, 0)?).checked_sub(value.offset)?;
        if converted.len() > capacity {
            converted.clear();
        }
        converted
    } else {
        bytes
    };

    Some(VersionValueA {
        len: bytes.len(),
        bytes,
        is_text: value.is_text,
    })
}
