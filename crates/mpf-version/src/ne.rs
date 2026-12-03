//! Raw lookup over 16-bit NE (`VS_VERSION_INFO_STRUCT16`) version blocks, from
//! `dlls/kernelbase/version.c`. This is only the block walk: the code-page
//! conversion `VerQueryValueW` applies to NE paths and values is not modeled.
//! Keys match ASCII letters case-insensitively; every read is bounds-checked.

use crate::{query::align4, VersionValue};

const KEY_OFFSET: usize = 4;

#[derive(Debug, Clone, Copy)]
struct Node {
    offset: usize,
    end: usize,
    value_len: u16,
    nul: usize,
}

impl Node {
    /// Reads the node at `offset`, which must lie inside `block[..limit]`.
    fn read(block: &[u8], offset: usize, limit: usize) -> Option<Node> {
        let header = block.get(offset..)?.get(..KEY_OFFSET)?;
        let w_length = usize::from(u16::from_le_bytes([header[0], header[1]]));
        let value_len = u16::from_le_bytes([header[2], header[3]]);
        let end = offset.checked_add(w_length)?;
        if w_length < KEY_OFFSET || end > limit.min(block.len()) {
            return None;
        }
        let key = &block[offset + KEY_OFFSET..end];
        let nul = offset + KEY_OFFSET + key.iter().position(|&b| b == 0)?;
        Some(Node {
            offset,
            end,
            value_len,
            nul,
        })
    }

    fn value_offset(&self) -> usize {
        self.offset + align4(self.nul + 1 - self.offset)
    }

    fn find_child(&self, block: &[u8], key: &[u8]) -> Option<Node> {
        let mut at = self.value_offset() + align4(usize::from(self.value_len));
        while at < self.end {
            let child = Node::read(block, at, self.end)?;
            if block[child.offset + KEY_OFFSET..child.nul].eq_ignore_ascii_case(key) {
                return Some(child);
            }
            at = child.offset + align4(child.end - child.offset);
        }
        None
    }

    fn value(&self) -> Option<VersionValue> {
        let aligned = self.value_offset();
        if self.value_len != 0 && aligned + usize::from(self.value_len) > self.end {
            return None;
        }
        Some(VersionValue {
            offset: aligned,
            len: self.value_len,
            is_text: false,
        })
    }
}

/// Walks a raw NE version block; the path ends at the first NUL and empty
/// components are skipped. Returns `None` for a missing key or malformed node.
/// Empty values report the aligned position, which can be at or past the node end.
pub fn query_ne_block(block: &[u8], sub_block: &[u8]) -> Option<VersionValue> {
    let path = &sub_block[..sub_block
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(sub_block.len())];
    let mut node = Node::read(block, 0, block.len())?;
    for component in path.split(|&b| b == b'\\').filter(|c| !c.is_empty()) {
        node = node.find_child(block, component)?;
    }
    node.value()
}
