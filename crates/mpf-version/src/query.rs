//! `VerQueryValueW` over 32-bit (wide-key) version blocks, from
//! `dlls/kernelbase/version.c`. 16-bit NE blocks are not modeled. Keys match
//! ASCII letters case-insensitively; Wine uses `wcsnicmp`, so non-ASCII keys
//! may compare differently. Every read is bounds-checked, and a node that lies
//! outside the block fails the query instead of reading past it.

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

/// ASCII case folding, the only folding this port models.
fn fold(unit: u16) -> u16 {
    if (u16::from(b'A')..=u16::from(b'Z')).contains(&unit) {
        unit + 32
    } else {
        unit
    }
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
/// their enclosing node. NE blocks and non-ASCII case folding are not supported.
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
