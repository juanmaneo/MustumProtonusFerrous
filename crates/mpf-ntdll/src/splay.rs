//! Safe arena-backed implementation of Wine's caller-positioned splay-tree
//! navigation and splaying routines.
//!
//! Insertion positions are chosen by the caller, as with `RtlInsertAsLeftChild`
//! and `RtlInsertAsRightChild`. Values live in an owned arena and are addressed
//! with tree-bound handles instead of intrusive raw pointers. The root is
//! represented explicitly and has no parent link; Wine marks it with a
//! self-parent pointer.

use std::error::Error;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// The side of a parent node where a child is linked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplayChildSide {
    /// The left child position.
    Left,
    /// The right child position.
    Right,
}

/// Errors returned by splay-tree operations.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SplayTreeError {
    /// A handle is stale, belongs to a different tree, or does not name a node.
    InvalidNodeId,
    /// A root insertion was requested while the tree already has a root.
    RootAlreadyOccupied,
    /// The requested child link already contains a node.
    PositionOccupied {
        /// The occupied child position.
        side: SplayChildSide,
    },
}

impl fmt::Display for SplayTreeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNodeId => {
                formatter.write_str("node id does not name a live node in this tree")
            }
            Self::RootAlreadyOccupied => formatter.write_str("the tree root is already occupied"),
            Self::PositionOccupied { side } => {
                let side_name = match side {
                    SplayChildSide::Left => "left",
                    SplayChildSide::Right => "right",
                };
                write!(
                    formatter,
                    "the {side_name} child position is already occupied"
                )
            }
        }
    }
}

impl Error for SplayTreeError {}

/// Opaque handle to a node owned by a [`SplayTree`].
///
/// A handle is valid only for the tree that created it and while that node
/// remains in the tree.
#[derive(Clone)]
pub struct SplayNodeId {
    owner: Arc<()>,
    index: usize,
}

impl fmt::Debug for SplayNodeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SplayNodeId")
            .field("index", &self.index)
            .finish()
    }
}

impl PartialEq for SplayNodeId {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.owner, &other.owner) && self.index == other.index
    }
}

impl Eq for SplayNodeId {}

impl Hash for SplayNodeId {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.owner).hash(state);
        self.index.hash(state);
    }
}

#[derive(Debug)]
struct Node<T> {
    value: T,
    parent: Option<usize>,
    left: Option<usize>,
    right: Option<usize>,
}

impl<T> Node<T> {
    fn new(value: T) -> Self {
        Self {
            value,
            parent: None,
            left: None,
            right: None,
        }
    }
}

/// A caller-positioned splay tree that owns its values in an arena.
///
/// This models `RtlSubtreePredecessor`, `RtlSubtreeSuccessor`,
/// `RtlRealPredecessor`, `RtlRealSuccessor`, and `RtlSplay` without exposing
/// intrusive pointer links. The caller chooses insertion positions; this type
/// performs no value comparisons or ordering checks.
#[derive(Debug)]
pub struct SplayTree<T> {
    owner: Arc<()>,
    nodes: Vec<Node<T>>,
    root: Option<usize>,
}

impl<T> SplayTree<T> {
    /// Creates an empty tree.
    #[must_use]
    pub fn new() -> Self {
        Self {
            owner: Arc::new(()),
            nodes: Vec::new(),
            root: None,
        }
    }

    /// Returns `true` if the tree contains no nodes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.root.is_none()
    }

    /// Returns the number of nodes in the tree.
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Returns the current root handle, or `None` if the tree is empty.
    #[must_use]
    pub fn root(&self) -> Option<SplayNodeId> {
        self.id_for_index(self.root)
    }

    /// Inserts the first node as the root.
    ///
    /// # Errors
    ///
    /// Returns [`SplayTreeError::RootAlreadyOccupied`] if the tree is not empty.
    pub fn insert_root(&mut self, value: T) -> Result<SplayNodeId, SplayTreeError> {
        if self.root.is_some() {
            return Err(SplayTreeError::RootAlreadyOccupied);
        }

        let node_index = self.allocate(value);
        self.root = Some(node_index);
        Ok(self.id_for_node(node_index))
    }

    /// Inserts a node at an empty child position.
    ///
    /// The caller supplies the insertion position, as with
    /// `RtlInsertAsLeftChild` and `RtlInsertAsRightChild`. No value comparison
    /// or ordering check is performed.
    ///
    /// # Errors
    ///
    /// Returns [`SplayTreeError::InvalidNodeId`] if `parent` belongs to another
    /// tree, and [`SplayTreeError::PositionOccupied`] if the requested child
    /// link is already occupied.
    pub fn insert_child(
        &mut self,
        parent: &SplayNodeId,
        side: SplayChildSide,
        value: T,
    ) -> Result<SplayNodeId, SplayTreeError> {
        let parent_index = self.validate(parent)?;
        let occupied_index = match side {
            SplayChildSide::Left => self.nodes[parent_index].left,
            SplayChildSide::Right => self.nodes[parent_index].right,
        };
        if occupied_index.is_some() {
            return Err(SplayTreeError::PositionOccupied { side });
        }

        let node_index = self.allocate(value);
        self.nodes[node_index].parent = Some(parent_index);
        match side {
            SplayChildSide::Left => self.nodes[parent_index].left = Some(node_index),
            SplayChildSide::Right => self.nodes[parent_index].right = Some(node_index),
        }
        Ok(self.id_for_node(node_index))
    }

    /// Returns a shared reference to the value named by `node_id`.
    ///
    /// # Errors
    ///
    /// Returns [`SplayTreeError::InvalidNodeId`] if `node_id` belongs to another
    /// tree or does not name a live node.
    pub fn get(&self, node_id: &SplayNodeId) -> Result<&T, SplayTreeError> {
        let node_index = self.validate(node_id)?;
        Ok(&self.nodes[node_index].value)
    }

    /// Returns the parent handle, or `None` for the root.
    ///
    /// # Errors
    ///
    /// Returns [`SplayTreeError::InvalidNodeId`] if `node_id` belongs to another
    /// tree or does not name a live node.
    pub fn parent(&self, node_id: &SplayNodeId) -> Result<Option<SplayNodeId>, SplayTreeError> {
        let node_index = self.validate(node_id)?;
        Ok(self.id_for_index(self.nodes[node_index].parent))
    }

    /// Returns the left and right child handles, using `None` for absent links.
    ///
    /// # Errors
    ///
    /// Returns [`SplayTreeError::InvalidNodeId`] if `node_id` belongs to another
    /// tree or does not name a live node.
    pub fn children(
        &self,
        node_id: &SplayNodeId,
    ) -> Result<(Option<SplayNodeId>, Option<SplayNodeId>), SplayTreeError> {
        let node_index = self.validate(node_id)?;
        Ok((
            self.id_for_index(self.nodes[node_index].left),
            self.id_for_index(self.nodes[node_index].right),
        ))
    }

    /// Returns the maximum node in `node_id`'s left subtree, or `None` when the
    /// node has no left child.
    ///
    /// # Errors
    ///
    /// Returns [`SplayTreeError::InvalidNodeId`] if `node_id` belongs to another
    /// tree or does not name a live node.
    pub fn subtree_predecessor(
        &self,
        node_id: &SplayNodeId,
    ) -> Result<Option<SplayNodeId>, SplayTreeError> {
        let node_index = self.validate(node_id)?;
        match self.nodes[node_index].left {
            Some(left_index) => Ok(Some(self.id_for_node(self.rightmost(left_index)))),
            None => Ok(None),
        }
    }

    /// Returns the minimum node in `node_id`'s right subtree, or `None` when the
    /// node has no right child.
    ///
    /// # Errors
    ///
    /// Returns [`SplayTreeError::InvalidNodeId`] if `node_id` belongs to another
    /// tree or does not name a live node.
    pub fn subtree_successor(
        &self,
        node_id: &SplayNodeId,
    ) -> Result<Option<SplayNodeId>, SplayTreeError> {
        let node_index = self.validate(node_id)?;
        match self.nodes[node_index].right {
            Some(right_index) => Ok(Some(self.id_for_node(self.leftmost(right_index)))),
            None => Ok(None),
        }
    }

    /// Returns the in-order predecessor of `node_id`, or `None` if it is the
    /// first node in the tree.
    ///
    /// # Errors
    ///
    /// Returns [`SplayTreeError::InvalidNodeId`] if `node_id` belongs to another
    /// tree or does not name a live node.
    pub fn real_predecessor(
        &self,
        node_id: &SplayNodeId,
    ) -> Result<Option<SplayNodeId>, SplayTreeError> {
        let node_index = self.validate(node_id)?;
        if let Some(left_index) = self.nodes[node_index].left {
            return Ok(Some(self.id_for_node(self.rightmost(left_index))));
        }

        let mut cursor = node_index;
        while let Some(parent_index) = self.nodes[cursor].parent {
            if self.nodes[parent_index].right == Some(cursor) {
                return Ok(Some(self.id_for_node(parent_index)));
            }
            cursor = parent_index;
        }
        Ok(None)
    }

    /// Returns the in-order successor of `node_id`, or `None` if it is the last
    /// node in the tree.
    ///
    /// # Errors
    ///
    /// Returns [`SplayTreeError::InvalidNodeId`] if `node_id` belongs to another
    /// tree or does not name a live node.
    pub fn real_successor(
        &self,
        node_id: &SplayNodeId,
    ) -> Result<Option<SplayNodeId>, SplayTreeError> {
        let node_index = self.validate(node_id)?;
        if let Some(right_index) = self.nodes[node_index].right {
            return Ok(Some(self.id_for_node(self.leftmost(right_index))));
        }

        let mut cursor = node_index;
        while let Some(parent_index) = self.nodes[cursor].parent {
            if self.nodes[parent_index].left == Some(cursor) {
                return Ok(Some(self.id_for_node(parent_index)));
            }
            cursor = parent_index;
        }
        Ok(None)
    }

    /// Splays `node_id` to the root and returns its handle.
    ///
    /// The node's identity and value are unchanged; only parent and child links
    /// are updated.
    ///
    /// # Errors
    ///
    /// Returns [`SplayTreeError::InvalidNodeId`] if `node_id` belongs to another
    /// tree or does not name a live node.
    pub fn splay(&mut self, node_id: &SplayNodeId) -> Result<SplayNodeId, SplayTreeError> {
        let node_index = self.validate(node_id)?;
        self.splay_index(node_index);
        Ok(self.id_for_node(node_index))
    }

    fn validate(&self, node_id: &SplayNodeId) -> Result<usize, SplayTreeError> {
        if !Arc::ptr_eq(&self.owner, &node_id.owner) || self.nodes.get(node_id.index).is_none() {
            return Err(SplayTreeError::InvalidNodeId);
        }
        Ok(node_id.index)
    }

    fn id_for_index(&self, node_index: Option<usize>) -> Option<SplayNodeId> {
        node_index.map(|index| self.id_for_node(index))
    }

    fn id_for_node(&self, node_index: usize) -> SplayNodeId {
        SplayNodeId {
            owner: Arc::clone(&self.owner),
            index: node_index,
        }
    }

    fn allocate(&mut self, value: T) -> usize {
        let node_index = self.nodes.len();
        self.nodes.push(Node::new(value));
        node_index
    }

    fn set_left(&mut self, parent_index: usize, child_index: Option<usize>) {
        self.nodes[parent_index].left = child_index;
        if let Some(child_node) = child_index {
            self.nodes[child_node].parent = Some(parent_index);
        }
    }

    fn set_right(&mut self, parent_index: usize, child_index: Option<usize>) {
        self.nodes[parent_index].right = child_index;
        if let Some(child_node) = child_index {
            self.nodes[child_node].parent = Some(parent_index);
        }
    }

    fn rotate_up(&mut self, node_index: usize) {
        let Some(parent_index) = self.nodes[node_index].parent else {
            return;
        };
        let grandparent_index = self.nodes[parent_index].parent;
        if self.nodes[parent_index].left == Some(node_index) {
            let moved_index = self.nodes[node_index].right;
            self.set_left(parent_index, moved_index);
            self.set_right(node_index, Some(parent_index));
        } else {
            let moved_index = self.nodes[node_index].left;
            self.set_right(parent_index, moved_index);
            self.set_left(node_index, Some(parent_index));
        }
        self.nodes[parent_index].parent = Some(node_index);
        self.nodes[node_index].parent = grandparent_index;
        if let Some(grandparent) = grandparent_index {
            if self.nodes[grandparent].left == Some(parent_index) {
                self.nodes[grandparent].left = Some(node_index);
            } else {
                self.nodes[grandparent].right = Some(node_index);
            }
        }
    }

    fn is_left_child(&self, node_index: usize) -> bool {
        match self.nodes[node_index].parent {
            Some(parent_index) => self.nodes[parent_index].left == Some(node_index),
            None => false,
        }
    }

    fn splay_index(&mut self, node_index: usize) {
        while let Some(parent_index) = self.nodes[node_index].parent {
            match self.nodes[parent_index].parent {
                None => self.rotate_up(node_index),
                Some(_) if self.is_left_child(node_index) == self.is_left_child(parent_index) => {
                    self.rotate_up(parent_index);
                    self.rotate_up(node_index);
                }
                Some(_) => {
                    self.rotate_up(node_index);
                    self.rotate_up(node_index);
                }
            }
        }
        self.root = Some(node_index);
    }

    fn leftmost(&self, mut node_index: usize) -> usize {
        while let Some(left_index) = self.nodes[node_index].left {
            node_index = left_index;
        }
        node_index
    }

    fn rightmost(&self, mut node_index: usize) -> usize {
        while let Some(right_index) = self.nodes[node_index].right {
            node_index = right_index;
        }
        node_index
    }
}

impl<T> Default for SplayTree<T> {
    fn default() -> Self {
        Self::new()
    }
}
