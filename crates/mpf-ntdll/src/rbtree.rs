//! Safe arena-backed implementation of Wine's caller-positioned red-black
//! tree routines, `RtlRbInsertNodeEx` and `RtlRbRemoveNode`.
//!
//! Nodes are owned by the tree and addressed through tree-bound generational
//! handles instead of embedded raw pointers. Insertion positions are supplied
//! by the caller; this module does not compare values or search for a position.

use std::error::Error;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

const NIL: usize = 0;

/// The side of a parent node where a child is linked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChildSide {
    /// The left child position.
    Left,
    /// The right child position.
    Right,
}

/// The color of a red-black tree node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RbColor {
    /// A red node.
    Red,
    /// A black node, including the tree's internal nil leaves.
    Black,
}

/// Errors returned by red-black tree operations.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RbTreeError {
    /// A handle is stale, belongs to a different tree, or does not name a node.
    InvalidNodeId,
    /// A root insertion was requested while the tree already has a root.
    RootAlreadyOccupied,
    /// The requested child link already contains a node.
    PositionOccupied {
        /// The occupied child position.
        side: ChildSide,
    },
}

impl fmt::Display for RbTreeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNodeId => {
                formatter.write_str("node id does not name a live node in this tree")
            }
            Self::RootAlreadyOccupied => formatter.write_str("the tree root is already occupied"),
            Self::PositionOccupied { side } => {
                let side_name = match side {
                    ChildSide::Left => "left",
                    ChildSide::Right => "right",
                };
                write!(
                    formatter,
                    "the {side_name} child position is already occupied"
                )
            }
        }
    }
}

impl Error for RbTreeError {}

/// Opaque handle to a node owned by an [`RbTree`].
///
/// A handle is valid only for the tree that created it and only while its node
/// remains in that tree. Removing a node invalidates its handle, even if the
/// arena later reuses the same slot.
#[derive(Clone)]
pub struct RbNodeId {
    owner: Arc<()>,
    index: usize,
    generation: u64,
}

impl fmt::Debug for RbNodeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RbNodeId")
            .field("index", &self.index)
            .field("generation", &self.generation)
            .finish()
    }
}

impl PartialEq for RbNodeId {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.owner, &other.owner)
            && self.index == other.index
            && self.generation == other.generation
    }
}

impl Eq for RbNodeId {}

impl Hash for RbNodeId {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.owner).hash(state);
        self.index.hash(state);
        self.generation.hash(state);
    }
}

#[derive(Debug)]
struct Node<T> {
    generation: u64,
    value: Option<T>,
    parent: usize,
    left: usize,
    right: usize,
    color: RbColor,
}

impl<T> Node<T> {
    fn nil() -> Self {
        Self {
            generation: 0,
            value: None,
            parent: NIL,
            left: NIL,
            right: NIL,
            color: RbColor::Black,
        }
    }

    fn new(generation: u64, value: T) -> Self {
        Self {
            generation,
            value: Some(value),
            parent: NIL,
            left: NIL,
            right: NIL,
            color: RbColor::Black,
        }
    }
}

/// A caller-positioned red-black tree that owns its values in an arena.
///
/// This models `RtlRbInsertNodeEx` and `RtlRbRemoveNode` without exposing
/// intrusive pointer links. The caller chooses the parent and child side for
/// insertion and is responsible for maintaining any value ordering; the tree
/// performs rotations and color fixups but does not compare values.
#[derive(Debug)]
pub struct RbTree<T> {
    owner: Arc<()>,
    nodes: Vec<Node<T>>,
    free: Vec<usize>,
    root: usize,
    minimum: usize,
    len: usize,
}

impl<T> RbTree<T> {
    /// Creates an empty tree.
    #[must_use]
    pub fn new() -> Self {
        Self {
            owner: Arc::new(()),
            nodes: vec![Node::nil()],
            free: Vec::new(),
            root: NIL,
            minimum: NIL,
            len: 0,
        }
    }

    /// Returns `true` if the tree contains no nodes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns the number of nodes in the tree.
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns the current root handle, or `None` if the tree is empty.
    #[must_use]
    pub fn root(&self) -> Option<RbNodeId> {
        self.id_for_index(self.root)
    }

    /// Returns the cached leftmost-node handle, or `None` if the tree is empty.
    ///
    /// This is the minimum value only when the caller maintains an ordered tree.
    #[must_use]
    pub fn minimum(&self) -> Option<RbNodeId> {
        self.id_for_index(self.minimum)
    }

    /// Inserts the first node as the black root.
    ///
    /// # Errors
    ///
    /// Returns [`RbTreeError::RootAlreadyOccupied`] if the tree is not empty.
    pub fn insert_root(&mut self, value: T) -> Result<RbNodeId, RbTreeError> {
        if self.root != NIL {
            return Err(RbTreeError::RootAlreadyOccupied);
        }

        let node_index = self.allocate(value);
        self.root = node_index;
        self.minimum = node_index;
        self.nodes[node_index].color = RbColor::Black;
        self.len += 1;
        Ok(self.id_for_node(node_index))
    }

    /// Inserts a red node at an empty child position and restores red-black
    /// invariants.
    ///
    /// The caller supplies the insertion position, as with
    /// `RtlRbInsertNodeEx`. No value comparison or ordering check is performed.
    /// If `parent` is the cached minimum and `side` is [`ChildSide::Left`], the
    /// inserted node becomes the new cached minimum.
    ///
    /// # Errors
    ///
    /// Returns [`RbTreeError::InvalidNodeId`] if `parent` is stale or belongs to
    /// another tree, and [`RbTreeError::PositionOccupied`] if the requested child
    /// link is already occupied.
    pub fn insert_child(
        &mut self,
        parent: &RbNodeId,
        side: ChildSide,
        value: T,
    ) -> Result<RbNodeId, RbTreeError> {
        let parent_index = self.validate(parent)?;
        let occupied_index = match side {
            ChildSide::Left => self.nodes[parent_index].left,
            ChildSide::Right => self.nodes[parent_index].right,
        };
        if occupied_index != NIL {
            return Err(RbTreeError::PositionOccupied { side });
        }

        let node_index = self.allocate(value);
        self.nodes[node_index].parent = parent_index;
        self.nodes[node_index].color = RbColor::Red;
        match side {
            ChildSide::Left => self.nodes[parent_index].left = node_index,
            ChildSide::Right => self.nodes[parent_index].right = node_index,
        }
        if self.minimum == parent_index && side == ChildSide::Left {
            self.minimum = node_index;
        }

        self.insertion_fixup(node_index);
        self.len += 1;
        Ok(self.id_for_node(node_index))
    }

    /// Removes the node named by `node_id`, returning its value.
    ///
    /// Removing a node with two children relocates the successor's link
    /// structure into the removed node's position while preserving both values'
    /// handle identities, matching Wine's intrusive-node behavior.
    ///
    /// # Errors
    ///
    /// Returns [`RbTreeError::InvalidNodeId`] if `node_id` is stale or belongs to
    /// another tree.
    pub fn remove_node(&mut self, node_id: &RbNodeId) -> Result<T, RbTreeError> {
        let node_index = self.validate(node_id)?;
        let removed_value = match self.nodes[node_index].value.take() {
            Some(value) => value,
            None => return Err(RbTreeError::InvalidNodeId),
        };

        let mut replacement_index = NIL;
        if self.nodes[node_index].right != NIL
            && (self.nodes[node_index].left != NIL || self.minimum == node_index)
        {
            replacement_index = self.leftmost(self.nodes[node_index].right);
            if self.minimum == node_index {
                self.minimum = replacement_index;
            }
        } else if self.minimum == node_index {
            self.minimum = self.nodes[node_index].parent;
        }
        if replacement_index == NIL || self.nodes[node_index].left == NIL {
            replacement_index = node_index;
        }

        let child_index = if self.nodes[replacement_index].left != NIL {
            self.nodes[replacement_index].left
        } else {
            self.nodes[replacement_index].right
        };
        let mut parent_index = self.nodes[replacement_index].parent;
        if parent_index == NIL {
            self.root = child_index;
        } else if replacement_index == self.nodes[parent_index].left {
            self.nodes[parent_index].left = child_index;
        } else {
            self.nodes[parent_index].right = child_index;
        }
        self.nodes[child_index].parent = parent_index;

        let needs_fixup = self.nodes[replacement_index].color == RbColor::Black;
        if node_index != replacement_index {
            let source_parent = self.nodes[node_index].parent;
            let source_left = self.nodes[node_index].left;
            let source_right = self.nodes[node_index].right;
            let source_color = self.nodes[node_index].color;

            self.nodes[replacement_index].parent = source_parent;
            self.nodes[replacement_index].left = source_left;
            self.nodes[replacement_index].right = source_right;
            self.nodes[replacement_index].color = source_color;

            if source_parent == NIL {
                self.root = replacement_index;
            } else if self.nodes[source_parent].left == node_index {
                self.nodes[source_parent].left = replacement_index;
            } else {
                self.nodes[source_parent].right = replacement_index;
            }
            if self.nodes[replacement_index].right != NIL {
                let right_child = self.nodes[replacement_index].right;
                self.nodes[right_child].parent = replacement_index;
            }
            if self.nodes[replacement_index].left != NIL {
                let left_child = self.nodes[replacement_index].left;
                self.nodes[left_child].parent = replacement_index;
            }
            if parent_index == node_index {
                parent_index = replacement_index;
                self.nodes[child_index].parent = parent_index;
            }
        }

        if needs_fixup {
            self.deletion_fixup(child_index, parent_index);
        }
        self.set_color(self.root, RbColor::Black);
        self.nodes[NIL].parent = NIL;
        self.len -= 1;
        self.release(node_index);
        Ok(removed_value)
    }

    /// Returns a shared reference to the value named by `node_id`.
    ///
    /// # Errors
    ///
    /// Returns [`RbTreeError::InvalidNodeId`] if `node_id` is stale or belongs
    /// to another tree.
    pub fn get(&self, node_id: &RbNodeId) -> Result<&T, RbTreeError> {
        let node_index = self.validate(node_id)?;
        match self.nodes[node_index].value.as_ref() {
            Some(value) => Ok(value),
            None => Err(RbTreeError::InvalidNodeId),
        }
    }

    /// Returns the parent handle, or `None` for the root.
    ///
    /// # Errors
    ///
    /// Returns [`RbTreeError::InvalidNodeId`] if `node_id` is stale or belongs
    /// to another tree.
    pub fn parent(&self, node_id: &RbNodeId) -> Result<Option<RbNodeId>, RbTreeError> {
        let node_index = self.validate(node_id)?;
        Ok(self.id_for_index(self.nodes[node_index].parent))
    }

    /// Returns the left and right child handles, using `None` for absent links.
    ///
    /// # Errors
    ///
    /// Returns [`RbTreeError::InvalidNodeId`] if `node_id` is stale or belongs
    /// to another tree.
    pub fn children(
        &self,
        node_id: &RbNodeId,
    ) -> Result<(Option<RbNodeId>, Option<RbNodeId>), RbTreeError> {
        let node_index = self.validate(node_id)?;
        Ok((
            self.id_for_index(self.nodes[node_index].left),
            self.id_for_index(self.nodes[node_index].right),
        ))
    }

    /// Returns the color of the node named by `node_id`.
    ///
    /// # Errors
    ///
    /// Returns [`RbTreeError::InvalidNodeId`] if `node_id` is stale or belongs
    /// to another tree.
    pub fn color(&self, node_id: &RbNodeId) -> Result<RbColor, RbTreeError> {
        let node_index = self.validate(node_id)?;
        Ok(self.nodes[node_index].color)
    }

    fn validate(&self, node_id: &RbNodeId) -> Result<usize, RbTreeError> {
        if !Arc::ptr_eq(&self.owner, &node_id.owner) {
            return Err(RbTreeError::InvalidNodeId);
        }
        match self.nodes.get(node_id.index) {
            Some(node)
                if node_id.index != NIL
                    && node.generation == node_id.generation
                    && node.value.is_some() =>
            {
                Ok(node_id.index)
            }
            _ => Err(RbTreeError::InvalidNodeId),
        }
    }

    fn id_for_index(&self, node_index: usize) -> Option<RbNodeId> {
        if node_index == NIL {
            None
        } else {
            Some(self.id_for_node(node_index))
        }
    }

    fn id_for_node(&self, node_index: usize) -> RbNodeId {
        RbNodeId {
            owner: Arc::clone(&self.owner),
            index: node_index,
            generation: self.nodes[node_index].generation,
        }
    }

    fn allocate(&mut self, value: T) -> usize {
        match self.free.pop() {
            Some(reused_index) => {
                let generation = self.nodes[reused_index].generation;
                self.nodes[reused_index] = Node::new(generation, value);
                reused_index
            }
            None => {
                let new_index = self.nodes.len();
                self.nodes.push(Node::new(0, value));
                new_index
            }
        }
    }

    fn release(&mut self, node_index: usize) {
        self.nodes[node_index].parent = NIL;
        self.nodes[node_index].left = NIL;
        self.nodes[node_index].right = NIL;
        self.nodes[node_index].color = RbColor::Black;
        if let Some(next_generation) = self.nodes[node_index].generation.checked_add(1) {
            self.nodes[node_index].generation = next_generation;
            self.free.push(node_index);
        }
    }

    fn leftmost(&self, mut node_index: usize) -> usize {
        while self.nodes[node_index].left != NIL {
            node_index = self.nodes[node_index].left;
        }
        node_index
    }

    fn color_at(&self, node_index: usize) -> RbColor {
        self.nodes[node_index].color
    }

    fn set_color(&mut self, node_index: usize, color: RbColor) {
        if node_index != NIL {
            self.nodes[node_index].color = color;
        }
    }

    fn rotate_left(&mut self, pivot: usize) {
        let promoted = self.nodes[pivot].right;
        let transferred = self.nodes[promoted].left;
        self.nodes[pivot].right = transferred;
        if transferred != NIL {
            self.nodes[transferred].parent = pivot;
        }

        let pivot_parent = self.nodes[pivot].parent;
        self.nodes[promoted].parent = pivot_parent;
        if pivot_parent == NIL {
            self.root = promoted;
        } else if pivot == self.nodes[pivot_parent].left {
            self.nodes[pivot_parent].left = promoted;
        } else {
            self.nodes[pivot_parent].right = promoted;
        }

        self.nodes[promoted].left = pivot;
        self.nodes[pivot].parent = promoted;
    }

    fn rotate_right(&mut self, pivot: usize) {
        let promoted = self.nodes[pivot].left;
        let transferred = self.nodes[promoted].right;
        self.nodes[pivot].left = transferred;
        if transferred != NIL {
            self.nodes[transferred].parent = pivot;
        }

        let pivot_parent = self.nodes[pivot].parent;
        self.nodes[promoted].parent = pivot_parent;
        if pivot_parent == NIL {
            self.root = promoted;
        } else if pivot == self.nodes[pivot_parent].right {
            self.nodes[pivot_parent].right = promoted;
        } else {
            self.nodes[pivot_parent].left = promoted;
        }

        self.nodes[promoted].right = pivot;
        self.nodes[pivot].parent = promoted;
    }

    fn insertion_fixup(&mut self, mut node_index: usize) {
        while self.color_at(self.nodes[node_index].parent) == RbColor::Red {
            let parent_index = self.nodes[node_index].parent;
            let grandparent_index = self.nodes[parent_index].parent;
            if parent_index == self.nodes[grandparent_index].left {
                let uncle_index = self.nodes[grandparent_index].right;
                if self.color_at(uncle_index) == RbColor::Red {
                    self.set_color(parent_index, RbColor::Black);
                    self.set_color(uncle_index, RbColor::Black);
                    self.set_color(grandparent_index, RbColor::Red);
                    node_index = grandparent_index;
                } else {
                    if node_index == self.nodes[parent_index].right {
                        node_index = parent_index;
                        self.rotate_left(node_index);
                    }
                    let recolor_parent = self.nodes[node_index].parent;
                    let recolor_grandparent = self.nodes[recolor_parent].parent;
                    self.set_color(recolor_parent, RbColor::Black);
                    self.set_color(recolor_grandparent, RbColor::Red);
                    self.rotate_right(recolor_grandparent);
                }
            } else {
                let uncle_index = self.nodes[grandparent_index].left;
                if self.color_at(uncle_index) == RbColor::Red {
                    self.set_color(parent_index, RbColor::Black);
                    self.set_color(uncle_index, RbColor::Black);
                    self.set_color(grandparent_index, RbColor::Red);
                    node_index = grandparent_index;
                } else {
                    if node_index == self.nodes[parent_index].left {
                        node_index = parent_index;
                        self.rotate_right(node_index);
                    }
                    let recolor_parent = self.nodes[node_index].parent;
                    let recolor_grandparent = self.nodes[recolor_parent].parent;
                    self.set_color(recolor_parent, RbColor::Black);
                    self.set_color(recolor_grandparent, RbColor::Red);
                    self.rotate_left(recolor_grandparent);
                }
            }
        }
        self.set_color(self.root, RbColor::Black);
    }

    fn deletion_fixup(&mut self, mut child_index: usize, mut parent_index: usize) {
        while child_index != self.root && self.color_at(child_index) == RbColor::Black {
            if parent_index == NIL {
                break;
            }
            if child_index == self.nodes[parent_index].left {
                let mut sibling_index = self.nodes[parent_index].right;
                if self.color_at(sibling_index) == RbColor::Red {
                    self.set_color(sibling_index, RbColor::Black);
                    self.set_color(parent_index, RbColor::Red);
                    self.rotate_left(parent_index);
                    sibling_index = self.nodes[parent_index].right;
                }
                let sibling_left = self.nodes[sibling_index].left;
                let sibling_right = self.nodes[sibling_index].right;
                if self.color_at(sibling_left) == RbColor::Black
                    && self.color_at(sibling_right) == RbColor::Black
                {
                    self.set_color(sibling_index, RbColor::Red);
                    child_index = parent_index;
                    parent_index = self.nodes[child_index].parent;
                } else {
                    if self.color_at(self.nodes[sibling_index].right) == RbColor::Black {
                        let near_child = self.nodes[sibling_index].left;
                        self.set_color(near_child, RbColor::Black);
                        self.set_color(sibling_index, RbColor::Red);
                        self.rotate_right(sibling_index);
                        sibling_index = self.nodes[parent_index].right;
                    }
                    let parent_color = self.color_at(parent_index);
                    self.set_color(sibling_index, parent_color);
                    self.set_color(parent_index, RbColor::Black);
                    let far_child = self.nodes[sibling_index].right;
                    self.set_color(far_child, RbColor::Black);
                    self.rotate_left(parent_index);
                    child_index = self.root;
                    parent_index = NIL;
                }
            } else {
                let mut sibling_index = self.nodes[parent_index].left;
                if self.color_at(sibling_index) == RbColor::Red {
                    self.set_color(sibling_index, RbColor::Black);
                    self.set_color(parent_index, RbColor::Red);
                    self.rotate_right(parent_index);
                    sibling_index = self.nodes[parent_index].left;
                }
                let sibling_left = self.nodes[sibling_index].left;
                let sibling_right = self.nodes[sibling_index].right;
                if self.color_at(sibling_left) == RbColor::Black
                    && self.color_at(sibling_right) == RbColor::Black
                {
                    self.set_color(sibling_index, RbColor::Red);
                    child_index = parent_index;
                    parent_index = self.nodes[child_index].parent;
                } else {
                    if self.color_at(self.nodes[sibling_index].left) == RbColor::Black {
                        let near_child = self.nodes[sibling_index].right;
                        self.set_color(near_child, RbColor::Black);
                        self.set_color(sibling_index, RbColor::Red);
                        self.rotate_left(sibling_index);
                        sibling_index = self.nodes[parent_index].left;
                    }
                    let parent_color = self.color_at(parent_index);
                    self.set_color(sibling_index, parent_color);
                    self.set_color(parent_index, RbColor::Black);
                    let far_child = self.nodes[sibling_index].left;
                    self.set_color(far_child, RbColor::Black);
                    self.rotate_right(parent_index);
                    child_index = self.root;
                    parent_index = NIL;
                }
            }
        }
        self.set_color(child_index, RbColor::Black);
    }
}

impl<T> Default for RbTree<T> {
    fn default() -> Self {
        Self::new()
    }
}
