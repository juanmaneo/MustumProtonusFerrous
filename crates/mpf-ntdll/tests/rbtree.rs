//! Integration tests for the public, arena-backed red-black tree API.
//!
//! The insertion and removal sequence follows Wine's `test_rb_tree`; the tests
//! assert the tree invariants and preserved node identities through that run.

use std::collections::{BTreeMap, HashSet};

use mpf_ntdll::rbtree::{ChildSide, RbColor, RbNodeId, RbTree, RbTreeError};

const WINE_VALUES: [i32; 20] = [
    44, 51, 6, 66, 69, 20, 87, 80, 72, 86, 90, 16, 54, 61, 62, 14, 27, 39, 42, 41,
];

struct WalkResult {
    entries: Vec<(i32, RbNodeId)>,
    black_height: usize,
}

fn walk_node(
    tree: &RbTree<i32>,
    node_id: &RbNodeId,
    expected_parent: Option<&RbNodeId>,
    visited: &mut HashSet<RbNodeId>,
) -> WalkResult {
    assert!(
        visited.insert(node_id.clone()),
        "the tree must not contain a cycle or a node linked from multiple parents"
    );
    let parent_link = tree
        .parent(node_id)
        .expect("visited node has a valid parent link");
    assert_eq!(
        parent_link.as_ref(),
        expected_parent,
        "every node must link back to its expected parent"
    );

    let node_color = tree.color(node_id).expect("visited node has a color");
    let (left_id, right_id) = tree
        .children(node_id)
        .expect("visited node has valid child links");
    let left_walk = match left_id.as_ref() {
        Some(child_id) => walk_node(tree, child_id, Some(node_id), visited),
        None => WalkResult {
            entries: Vec::new(),
            black_height: 1,
        },
    };
    let right_walk = match right_id.as_ref() {
        Some(child_id) => walk_node(tree, child_id, Some(node_id), visited),
        None => WalkResult {
            entries: Vec::new(),
            black_height: 1,
        },
    };
    assert_eq!(
        left_walk.black_height, right_walk.black_height,
        "all paths below a node must have equal black height"
    );
    if node_color == RbColor::Red {
        if let Some(left_child_id) = left_id.as_ref() {
            assert_eq!(
                tree.color(left_child_id).expect("left child is live"),
                RbColor::Black,
                "a red node must not have a red left child"
            );
        }
        if let Some(right_child_id) = right_id.as_ref() {
            assert_eq!(
                tree.color(right_child_id).expect("right child is live"),
                RbColor::Black,
                "a red node must not have a red right child"
            );
        }
    }

    let node_value = *tree.get(node_id).expect("visited node has a value");
    let mut entries = left_walk.entries;
    entries.push((node_value, node_id.clone()));
    entries.extend(right_walk.entries);
    let mut black_height = left_walk.black_height;
    if node_color == RbColor::Black {
        black_height += 1;
    }
    WalkResult {
        entries,
        black_height,
    }
}

fn assert_rb_invariants(tree: &RbTree<i32>) -> Vec<i32> {
    assert_eq!(
        tree.is_empty(),
        tree.root().is_none(),
        "emptiness agrees with the presence of a root"
    );
    let Some(root_id) = tree.root() else {
        assert_eq!(tree.minimum(), None, "an empty tree has no cached minimum");
        assert_eq!(tree.len(), 0, "an empty tree has no live nodes");
        return Vec::new();
    };
    assert_eq!(
        tree.parent(&root_id).expect("root handle is live"),
        None,
        "the root has no parent"
    );
    assert_eq!(
        tree.color(&root_id).expect("root handle is live"),
        RbColor::Black,
        "the root is black"
    );

    let mut visited = HashSet::new();
    let walk = walk_node(tree, &root_id, None, &mut visited);
    assert_eq!(
        visited.len(),
        tree.len(),
        "every live node is reachable exactly once from the root"
    );
    assert_eq!(
        walk.entries.len(),
        tree.len(),
        "in-order traversal visits every live node"
    );
    let expected_minimum = walk.entries.first().map(|(_, id)| id.clone());
    assert_eq!(
        tree.minimum(),
        expected_minimum,
        "the cached minimum is the leftmost node"
    );

    let values: Vec<i32> = walk.entries.iter().map(|(value, _)| *value).collect();
    assert!(
        values.windows(2).all(|pair| pair[0] <= pair[1]),
        "in-order values remain sorted"
    );
    values
}

fn insert_ordered(tree: &mut RbTree<i32>, value: i32) -> RbNodeId {
    let Some(first_root) = tree.root() else {
        return tree
            .insert_root(value)
            .expect("the first ordered value becomes the root");
    };
    let mut parent_id = first_root;
    loop {
        let parent_value = *tree
            .get(&parent_id)
            .expect("insertion cursor names a live node");
        let side = if value < parent_value {
            ChildSide::Left
        } else {
            ChildSide::Right
        };
        let (left_child, right_child) = tree
            .children(&parent_id)
            .expect("insertion cursor has child links");
        let next_child = match side {
            ChildSide::Left => left_child,
            ChildSide::Right => right_child,
        };
        match next_child {
            Some(child_id) => parent_id = child_id,
            None => {
                return tree
                    .insert_child(&parent_id, side, value)
                    .expect("the selected insertion position is empty");
            }
        }
    }
}

#[test]
fn test_rb_tree_replays_wine_insertion_and_removal_sequence() {
    let mut tree = RbTree::<i32>::default();
    assert!(tree.is_empty(), "a default tree starts empty");
    let mut node_ids = Vec::new();

    for (position, value) in WINE_VALUES.iter().copied().enumerate() {
        let node_id = insert_ordered(&mut tree, value);
        node_ids.push((value, node_id));

        let actual_values = assert_rb_invariants(&tree);
        let mut expected_values = WINE_VALUES[..=position].to_vec();
        expected_values.sort_unstable();
        assert_eq!(actual_values, expected_values, "insertion {position}");

        let actual_minimum = tree
            .minimum()
            .map(|minimum_id| *tree.get(&minimum_id).expect("minimum handle is live"));
        let expected_minimum = WINE_VALUES[..=position].iter().copied().min();
        assert_eq!(actual_minimum, expected_minimum, "insertion {position}");
    }

    for (position, (expected_value, node_id)) in node_ids.iter().enumerate() {
        let removed_value = tree
            .remove_node(node_id)
            .expect("each inserted Wine test node can be removed");
        assert_eq!(removed_value, *expected_value, "removal {position}");
        assert_eq!(
            tree.get(node_id),
            Err(RbTreeError::InvalidNodeId),
            "removal invalidates the removed node's handle"
        );

        let actual_values = assert_rb_invariants(&tree);
        let mut expected_values: Vec<i32> = node_ids[position + 1..]
            .iter()
            .map(|(value, _)| *value)
            .collect();
        expected_values.sort_unstable();
        assert_eq!(actual_values, expected_values, "removal {position}");
        for (remaining_value, remaining_id) in &node_ids[position + 1..] {
            assert_eq!(
                *tree
                    .get(remaining_id)
                    .expect("a remaining handle still names its original value"),
                *remaining_value,
                "removal {position} preserves surviving node identity"
            );
        }
    }

    assert!(tree.is_empty(), "removing every node empties the tree");
    assert_eq!(tree.root(), None, "an empty tree has no root");
    assert_eq!(tree.minimum(), None, "an empty tree has no minimum");
}

#[test]
fn test_rb_tree_rejects_occupied_positions_and_invalid_handles() {
    let mut tree = RbTree::new();
    let root_id = tree.insert_root(10).expect("the root position is empty");
    assert_eq!(
        tree.insert_root(20),
        Err(RbTreeError::RootAlreadyOccupied),
        "a second root insertion is rejected"
    );

    let left_id = tree
        .insert_child(&root_id, ChildSide::Left, 5)
        .expect("the left child position is empty");
    assert_eq!(
        tree.insert_child(&root_id, ChildSide::Left, 4),
        Err(RbTreeError::PositionOccupied {
            side: ChildSide::Left,
        }),
        "an occupied left position is rejected"
    );
    let right_id = tree
        .insert_child(&root_id, ChildSide::Right, 15)
        .expect("the right child position is empty");
    assert_eq!(
        tree.insert_child(&root_id, ChildSide::Right, 16),
        Err(RbTreeError::PositionOccupied {
            side: ChildSide::Right,
        }),
        "an occupied right position is rejected"
    );
    assert_eq!(tree.len(), 3, "failed insertions do not change the tree");

    let mut foreign_tree = RbTree::new();
    let foreign_id = foreign_tree
        .insert_root(99)
        .expect("the other tree is empty");
    assert_eq!(
        tree.get(&foreign_id),
        Err(RbTreeError::InvalidNodeId),
        "a handle from another tree is rejected"
    );
    assert_eq!(
        tree.parent(&foreign_id),
        Err(RbTreeError::InvalidNodeId),
        "parent lookup rejects a foreign handle"
    );
    assert_eq!(
        tree.children(&foreign_id),
        Err(RbTreeError::InvalidNodeId),
        "child lookup rejects a foreign handle"
    );
    assert_eq!(
        tree.color(&foreign_id),
        Err(RbTreeError::InvalidNodeId),
        "color lookup rejects a foreign handle"
    );
    assert_eq!(
        tree.insert_child(&foreign_id, ChildSide::Left, 100),
        Err(RbTreeError::InvalidNodeId),
        "insertion rejects a foreign parent"
    );
    assert_eq!(
        tree.remove_node(&foreign_id),
        Err(RbTreeError::InvalidNodeId),
        "removal rejects a foreign handle"
    );

    assert_eq!(
        tree.remove_node(&left_id)
            .expect("a live node can be removed"),
        5,
        "removal returns the selected node's value"
    );
    assert_eq!(
        tree.get(&left_id),
        Err(RbTreeError::InvalidNodeId),
        "a removed handle is stale"
    );
    assert_eq!(
        tree.parent(&left_id),
        Err(RbTreeError::InvalidNodeId),
        "parent lookup rejects a stale handle"
    );
    assert_eq!(
        tree.children(&left_id),
        Err(RbTreeError::InvalidNodeId),
        "child lookup rejects a stale handle"
    );
    assert_eq!(
        tree.color(&left_id),
        Err(RbTreeError::InvalidNodeId),
        "color lookup rejects a stale handle"
    );
    assert_eq!(
        tree.insert_child(&left_id, ChildSide::Left, 4),
        Err(RbTreeError::InvalidNodeId),
        "insertion rejects a stale parent"
    );
    assert_eq!(
        tree.remove_node(&left_id),
        Err(RbTreeError::InvalidNodeId),
        "removal rejects a stale handle"
    );

    assert_eq!(
        RbTreeError::InvalidNodeId.to_string(),
        "node id does not name a live node in this tree"
    );
    assert_eq!(
        RbTreeError::RootAlreadyOccupied.to_string(),
        "the tree root is already occupied"
    );
    assert_eq!(
        RbTreeError::PositionOccupied {
            side: ChildSide::Right,
        }
        .to_string(),
        "the right child position is already occupied"
    );
    assert!(
        format!("{root_id:?}").contains("RbNodeId"),
        "node handles have a useful debug representation"
    );
    assert_eq!(
        tree.get(&right_id).expect("the right node remains live"),
        &15,
        "rejected operations do not damage surviving nodes"
    );
}

#[test]
fn test_rb_tree_slot_reuse_does_not_revive_a_stale_handle() {
    let mut tree = RbTree::new();
    let stale_id = tree.insert_root(42).expect("the tree is empty");
    assert_eq!(
        tree.remove_node(&stale_id)
            .expect("the root can be removed"),
        42
    );

    let current_id = tree
        .insert_root(84)
        .expect("the emptied tree accepts a new root");
    assert_ne!(
        stale_id, current_id,
        "reusing a slot assigns a new node identity"
    );
    assert_eq!(
        tree.get(&stale_id),
        Err(RbTreeError::InvalidNodeId),
        "the old handle remains stale after slot reuse"
    );
    assert_eq!(
        *tree.get(&current_id).expect("the new root handle is live"),
        84
    );
}

#[test]
fn test_rb_tree_matches_ordered_model_under_deterministic_mutations() {
    let mut tree = RbTree::new();
    let mut model = BTreeMap::<i32, RbNodeId>::new();
    let mut state = 0x91e1_0da5_c79e_7b1d_u64;

    for _ in 0..2000 {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let value = i32::try_from((state >> 32) % 128).expect("value is below 128");
        if state & 1 == 0 {
            if let std::collections::btree_map::Entry::Vacant(entry) = model.entry(value) {
                let node_id = insert_ordered(&mut tree, value);
                entry.insert(node_id);
            }
        } else if let Some(node_id) = model.remove(&value) {
            assert_eq!(
                tree.remove_node(&node_id)
                    .expect("the model's live handle can be removed"),
                value,
                "the removed payload matches the model key"
            );
        }

        let actual_values = assert_rb_invariants(&tree);
        let expected_values: Vec<i32> = model.keys().copied().collect();
        assert_eq!(actual_values, expected_values, "operation state {state}");
        for (expected_value, node_id) in &model {
            assert_eq!(
                *tree
                    .get(node_id)
                    .expect("the model's handle names its live value"),
                *expected_value,
                "operation state {state} preserves each node payload"
            );
        }
    }
}
