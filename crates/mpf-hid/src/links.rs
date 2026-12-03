//! `HidP_GetLinkCollectionNodes`.

use std::fmt;

use crate::{LinkCollectionNode, PreparsedData, Status, HIDP_STATUS_BUFFER_TOO_SMALL};

/// The error of `get_link_collection_nodes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LinkCollectionError {
    /// The output holds fewer nodes than the device has; `required` is the node count.
    BufferTooSmall { required: usize },
}

impl LinkCollectionError {
    /// The `HIDP_STATUS_*` code that C returns for this error.
    #[must_use]
    pub fn status(&self) -> Status {
        match self {
            LinkCollectionError::BufferTooSmall { .. } => HIDP_STATUS_BUFFER_TOO_SMALL,
        }
    }
}

impl fmt::Display for LinkCollectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LinkCollectionError::BufferTooSmall { required } => {
                write!(f, "output too small for {required} link collection nodes")
            }
        }
    }
}

impl std::error::Error for LinkCollectionError {}

/// `HidP_GetLinkCollectionNodes`: copies the nodes into `out` and returns their count.
///
/// # Errors
/// `LinkCollectionError::BufferTooSmall` when `out` is shorter than the node list;
/// nothing is written then.
pub fn get_link_collection_nodes(
    p: &PreparsedData,
    out: &mut [LinkCollectionNode],
) -> Result<usize, LinkCollectionError> {
    let nodes = &p.link_collection_nodes;
    let dst = out
        .get_mut(..nodes.len())
        .ok_or(LinkCollectionError::BufferTooSmall {
            required: nodes.len(),
        })?;
    // C's CollectionType is an 8-bit bitfield, so the assignment keeps only the low byte.
    for (slot, node) in dst.iter_mut().zip(nodes) {
        *slot = LinkCollectionNode {
            collection_type: node.collection_type & 0xff,
            ..*node
        };
    }
    Ok(nodes.len())
}
