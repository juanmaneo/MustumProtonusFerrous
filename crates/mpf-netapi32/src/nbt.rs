//! NetBIOS name encoding, query packets, and NBSTAT answer parsing from Wine's `nbt.c`.
//!
//! The name and scope are byte strings. The C code keeps a NetBIOS name in 16 units and a scope
//! in 255 bytes, and both stop at the first NUL.

const NCBNAMSZ: usize = 16;
const MAX_SCOPE_LEN: usize = 255;
const NBNS_CLASS_INTERNET: u16 = 1;

/// One entry from an NBSTAT node-status response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeStatusName {
    pub name: [u8; NCBNAMSZ],
    pub registered: bool,
    pub group: bool,
    pub deregistered: bool,
    pub duplicate: bool,
}

/// The deterministic data decoded from an NBSTAT node-status response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeStatus {
    pub names: Vec<NodeStatusName>,
    pub adapter_type: u8,
    pub adapter_address: [u8; 6],
}

/// The smallest buffer that `name_request` accepts: a 16-byte name and a 255-byte scope.
pub const SIMPLE_NAME_QUERY_PKT_SIZE: usize = 16 + 255;

/// The bytes before the first NUL, and at most `max` of them.
fn c_bytes(s: &[u8], max: usize) -> &[u8] {
    let s = &s[..s.len().min(max)];
    &s[..s.iter().position(|&b| b == 0).unwrap_or(s.len())]
}

/// `NetBTNameEncode`: the length byte, the 32 half-ASCII name characters, the scope, and a
/// terminating NUL. A short name is padded with `CA`, which encodes a space.
pub fn encode_name(name: &[u8], scope: &[u8]) -> Vec<u8> {
    let name = c_bytes(name, NCBNAMSZ);
    let mut out = vec![(2 * NCBNAMSZ) as u8];
    for &byte in name {
        out.push((byte >> 4) + b'A');
        out.push((byte & 0x0f) + b'A');
    }
    for _ in name.len()..NCBNAMSZ {
        out.extend_from_slice(b"CA");
    }
    out.extend_from_slice(c_bytes(scope, MAX_SCOPE_LEN));
    out.push(0);
    out
}

/// Parses the NBSTAT answer data from `NetBTNodeStatusAnswerCallback`.
///
/// The first byte is the name count; each name occupies 16 bytes followed by two flag bytes.
/// Trailing adapter-address bytes are copied up to six bytes. Incomplete name records are
/// rejected rather than read past the answer buffer.
pub fn parse_node_status(data: &[u8]) -> Option<NodeStatus> {
    let count = usize::from(*data.first()?);
    let records_end = 1 + count * (NCBNAMSZ + 2);
    if data.len() < records_end {
        return None;
    }

    let mut names = Vec::with_capacity(count);
    for record in data[1..records_end].as_chunks::<{ NCBNAMSZ + 2 }>().0 {
        let mut name = [0; NCBNAMSZ];
        name.copy_from_slice(&record[..NCBNAMSZ]);
        let flags = record[NCBNAMSZ];
        names.push(NodeStatusName {
            name,
            registered: flags & 0x98 == 0,
            group: flags & 0x80 != 0,
            deregistered: flags & 0x10 != 0,
            duplicate: flags & 0x08 != 0,
        });
    }

    let mut adapter_address = [0; 6];
    let address = &data[records_end..];
    let address_len = address.len().min(adapter_address.len());
    adapter_address[..address_len].copy_from_slice(&address[..address_len]);

    Some(NodeStatus {
        names,
        adapter_type: 0xfe,
        adapter_address,
    })
}

/// `NetBTNameReq`: creates a name query packet for `name` with transaction id `xid`, question type
/// `qtype`, and the broadcast flag. Returns `None` when `capacity` is below
/// [`SIMPLE_NAME_QUERY_PKT_SIZE`], or when the packet does not fit in `capacity`.
pub fn name_request(
    name: &[u8],
    xid: u16,
    qtype: u16,
    broadcast: bool,
    scope: &[u8],
    capacity: usize,
) -> Option<Vec<u8>> {
    if capacity < SIMPLE_NAME_QUERY_PKT_SIZE {
        return None;
    }
    let flags: u16 = if broadcast { 0x0110 } else { 0x0100 };
    let mut out = Vec::new();
    for word in [xid, flags, 1, 0, 0, 0] {
        out.extend_from_slice(&word.to_be_bytes());
    }
    out.extend(encode_name(name, scope));
    out.extend_from_slice(&qtype.to_be_bytes());
    out.extend_from_slice(&NBNS_CLASS_INTERNET.to_be_bytes());
    (out.len() <= capacity).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::{parse_node_status, NodeStatusName};

    #[test]
    fn node_status_decodes_names_flags_and_adapter_address() {
        let mut answer = vec![2];
        let mut first_name = [0; 16];
        first_name[..4].copy_from_slice(b"NODE");
        answer.extend_from_slice(&first_name);
        answer.extend_from_slice(&[0x98, 0]);
        let mut second_name = [0; 16];
        second_name[..4].copy_from_slice(b"WORK");
        answer.extend_from_slice(&second_name);
        answer.extend_from_slice(&[0x04, 0]);
        answer.extend_from_slice(&[1, 2, 3, 4, 5, 6]);

        let status = parse_node_status(&answer).unwrap();
        assert_eq!(status.adapter_type, 0xfe);
        assert_eq!(status.adapter_address, [1, 2, 3, 4, 5, 6]);
        assert_eq!(
            status.names,
            [
                NodeStatusName {
                    name: first_name,
                    registered: false,
                    group: true,
                    deregistered: true,
                    duplicate: true,
                },
                NodeStatusName {
                    name: second_name,
                    registered: true,
                    group: false,
                    deregistered: false,
                    duplicate: false,
                },
            ]
        );
        assert!(parse_node_status(&answer[..answer.len() - 7]).is_none());
        assert!(parse_node_status(&[]).is_none());
    }
}
