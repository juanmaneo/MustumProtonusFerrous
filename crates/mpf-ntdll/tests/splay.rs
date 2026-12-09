//! Integration tests for the caller-positioned splay-tree API.
//!
//! The seven-node shape and expected navigation, splay, and deletion results
//! follow Wine's `test_RtlSubtreePredecessor`, `test_RtlSubtreeSuccessor`,
//! `test_RtlRealPredecessor`, `test_RtlRealSuccessor`, `test_RtlSplay`,
//! `test_RtlDeleteNoSplay`, and `test_RtlDelete`.

use std::collections::HashSet;

use mpf_ntdll::splay::{SplayChildSide, SplayNodeId, SplayTree, SplayTreeError};

type ChildLinks = (Option<usize>, Option<usize>);

const BALANCED_CHILDREN: [ChildLinks; 7] = [
    (None, None),
    (Some(0), Some(2)),
    (None, None),
    (Some(1), Some(5)),
    (None, None),
    (Some(4), Some(6)),
    (None, None),
];

const EXPECTED_SPLAY_CHILDREN: [[ChildLinks; 7]; 7] = [
    [
        (None, Some(1)),
        (None, Some(3)),
        (None, None),
        (Some(2), Some(5)),
        (None, None),
        (Some(4), Some(6)),
        (None, None),
    ],
    [
        (None, None),
        (Some(0), Some(3)),
        (None, None),
        (Some(2), Some(5)),
        (None, None),
        (Some(4), Some(6)),
        (None, None),
    ],
    [
        (None, None),
        (Some(0), None),
        (Some(1), Some(3)),
        (None, Some(5)),
        (None, None),
        (Some(4), Some(6)),
        (None, None),
    ],
    [
        (None, None),
        (Some(0), Some(2)),
        (None, None),
        (Some(1), Some(5)),
        (None, None),
        (Some(4), Some(6)),
        (None, None),
    ],
    [
        (None, None),
        (Some(0), Some(2)),
        (None, None),
        (Some(1), None),
        (Some(3), Some(5)),
        (None, Some(6)),
        (None, None),
    ],
    [
        (None, None),
        (Some(0), Some(2)),
        (None, None),
        (Some(1), Some(4)),
        (None, None),
        (Some(3), Some(6)),
        (None, None),
    ],
    [
        (None, None),
        (Some(0), Some(2)),
        (None, None),
        (Some(1), Some(4)),
        (None, None),
        (Some(3), None),
        (Some(5), None),
    ],
];

const EXPECTED_DELETE_NO_SPLAY_ROOTS: [usize; 7] = [3, 3, 3, 2, 3, 3, 3];

const EXPECTED_DELETE_NO_SPLAY_CHILDREN: [[ChildLinks; 7]; 7] = [
    [
        (None, None),
        (None, Some(2)),
        (None, None),
        (Some(1), Some(5)),
        (None, None),
        (Some(4), Some(6)),
        (None, None),
    ],
    [
        (None, Some(2)),
        (None, None),
        (None, None),
        (Some(0), Some(5)),
        (None, None),
        (Some(4), Some(6)),
        (None, None),
    ],
    [
        (None, None),
        (Some(0), None),
        (None, None),
        (Some(1), Some(5)),
        (None, None),
        (Some(4), Some(6)),
        (None, None),
    ],
    [
        (None, None),
        (Some(0), None),
        (Some(1), Some(5)),
        (None, None),
        (None, None),
        (Some(4), Some(6)),
        (None, None),
    ],
    [
        (None, None),
        (Some(0), Some(2)),
        (None, None),
        (Some(1), Some(5)),
        (None, None),
        (None, Some(6)),
        (None, None),
    ],
    [
        (None, None),
        (Some(0), Some(2)),
        (None, None),
        (Some(1), Some(4)),
        (None, Some(6)),
        (None, None),
        (None, None),
    ],
    [
        (None, None),
        (Some(0), Some(2)),
        (None, None),
        (Some(1), Some(5)),
        (None, None),
        (Some(4), None),
        (None, None),
    ],
];

const EXPECTED_DELETE_ROOTS: [usize; 7] = [1, 0, 1, 1, 5, 4, 5];

const EXPECTED_DELETE_CHILDREN: [[ChildLinks; 7]; 7] = [
    [
        (None, None),
        (None, Some(3)),
        (None, None),
        (Some(2), Some(5)),
        (None, None),
        (Some(4), Some(6)),
        (None, None),
    ],
    [
        (None, Some(3)),
        (None, None),
        (None, None),
        (Some(2), Some(5)),
        (None, None),
        (Some(4), Some(6)),
        (None, None),
    ],
    [
        (None, None),
        (Some(0), Some(3)),
        (None, None),
        (None, Some(5)),
        (None, None),
        (Some(4), Some(6)),
        (None, None),
    ],
    [
        (None, None),
        (Some(0), Some(2)),
        (None, Some(5)),
        (None, None),
        (None, None),
        (Some(4), Some(6)),
        (None, None),
    ],
    [
        (None, None),
        (Some(0), Some(2)),
        (None, None),
        (Some(1), None),
        (None, None),
        (Some(3), Some(6)),
        (None, None),
    ],
    [
        (None, None),
        (Some(0), Some(2)),
        (None, None),
        (Some(1), None),
        (Some(3), Some(6)),
        (None, None),
        (None, None),
    ],
    [
        (None, None),
        (Some(0), Some(2)),
        (None, None),
        (Some(1), Some(4)),
        (None, None),
        (Some(3), None),
        (None, None),
    ],
];

fn seven_node_tree() -> (SplayTree<i32>, [SplayNodeId; 7]) {
    let mut tree = SplayTree::new();
    let id3 = tree
        .insert_root(3)
        .expect("the initial root position is empty");
    let id1 = tree
        .insert_child(&id3, SplayChildSide::Left, 1)
        .expect("the root's left child position is empty");
    let id5 = tree
        .insert_child(&id3, SplayChildSide::Right, 5)
        .expect("the root's right child position is empty");
    let id0 = tree
        .insert_child(&id1, SplayChildSide::Left, 0)
        .expect("node 1 has an empty left position");
    let id2 = tree
        .insert_child(&id1, SplayChildSide::Right, 2)
        .expect("node 1 has an empty right position");
    let id4 = tree
        .insert_child(&id5, SplayChildSide::Left, 4)
        .expect("node 5 has an empty left position");
    let id6 = tree
        .insert_child(&id5, SplayChildSide::Right, 6)
        .expect("node 5 has an empty right position");

    (tree, [id0, id1, id2, id3, id4, id5, id6])
}

fn assert_topology(
    tree: &SplayTree<i32>,
    node_ids: &[SplayNodeId; 7],
    expected_root: usize,
    expected_children: &[ChildLinks; 7],
) {
    assert_eq!(
        tree.root().as_ref(),
        Some(&node_ids[expected_root]),
        "the expected node is the root"
    );
    assert_eq!(tree.len(), 7, "the topology contains seven live nodes");
    assert!(!tree.is_empty(), "a seven-node topology is not empty");

    let unique_ids: HashSet<SplayNodeId> = node_ids.iter().cloned().collect();
    assert_eq!(
        unique_ids.len(),
        node_ids.len(),
        "every node handle is unique"
    );

    for (node_index, node_id) in node_ids.iter().enumerate() {
        let (left_id, right_id) = tree
            .children(node_id)
            .expect("each expected node handle is live");
        let expected_left = expected_children[node_index]
            .0
            .map(|child_index| node_ids[child_index].clone());
        let expected_right = expected_children[node_index]
            .1
            .map(|child_index| node_ids[child_index].clone());
        assert_eq!(
            (left_id, right_id),
            (expected_left, expected_right),
            "node {node_index} has the expected children"
        );

        let expected_parent = expected_children.iter().enumerate().find_map(
            |(parent_index, (left_index, right_index))| {
                if *left_index == Some(node_index) || *right_index == Some(node_index) {
                    Some(&node_ids[parent_index])
                } else {
                    None
                }
            },
        );
        let actual_parent = tree
            .parent(node_id)
            .expect("each expected node handle has a parent link");
        assert_eq!(
            actual_parent.as_ref(),
            expected_parent,
            "node {node_index} has the expected parent"
        );
        assert_eq!(
            *tree.get(node_id).expect("each expected node has a value"),
            i32::try_from(node_index).expect("node index is below seven"),
            "splaying preserves node values and identities"
        );
    }
    assert_eq!(
        tree.parent(&node_ids[expected_root])
            .expect("the root handle is live"),
        None,
        "the safe API represents the root with no parent"
    );
}

fn assert_deletion_topology(
    tree: &SplayTree<i32>,
    node_ids: &[SplayNodeId; 7],
    removed_index: usize,
    expected_root: usize,
    expected_children: &[ChildLinks; 7],
) {
    assert_eq!(
        tree.root().as_ref(),
        Some(&node_ids[expected_root]),
        "the expected node is the root after deletion"
    );
    assert_eq!(tree.len(), 6, "deletion leaves six live nodes");
    assert!(!tree.is_empty(), "deletion leaves a nonempty tree");

    let mut live_ids = HashSet::new();
    for (node_index, node_id) in node_ids.iter().enumerate() {
        if node_index == removed_index {
            assert_eq!(
                tree.get(node_id),
                Err(SplayTreeError::InvalidNodeId),
                "the removed handle is stale"
            );
            continue;
        }

        assert!(
            live_ids.insert(node_id.clone()),
            "each remaining node has one unique handle"
        );
        let (left_id, right_id) = tree
            .children(node_id)
            .expect("each remaining node handle is live");
        let expected_left = expected_children[node_index]
            .0
            .map(|child_index| node_ids[child_index].clone());
        let expected_right = expected_children[node_index]
            .1
            .map(|child_index| node_ids[child_index].clone());
        assert_eq!(
            (left_id, right_id),
            (expected_left, expected_right),
            "node {node_index} has the expected children after deletion"
        );

        let expected_parent = expected_children.iter().enumerate().find_map(
            |(parent_index, (left_index, right_index))| {
                if *left_index == Some(node_index) || *right_index == Some(node_index) {
                    Some(&node_ids[parent_index])
                } else {
                    None
                }
            },
        );
        let actual_parent = tree
            .parent(node_id)
            .expect("each remaining node has a parent link");
        assert_eq!(
            actual_parent.as_ref(),
            expected_parent,
            "node {node_index} has the expected parent after deletion"
        );
        assert_eq!(
            *tree.get(node_id).expect("each remaining node has a value"),
            i32::try_from(node_index).expect("node index is below seven"),
            "deletion preserves surviving node identity"
        );
    }
    assert_eq!(live_ids.len(), tree.len(), "all remaining nodes are live");
    assert_eq!(
        tree.parent(&node_ids[expected_root])
            .expect("the root handle is live"),
        None,
        "the root has no parent after deletion"
    );
}

fn value_of(tree: &SplayTree<i32>, node_id: Option<SplayNodeId>) -> Option<i32> {
    node_id.map(|id| *tree.get(&id).expect("returned navigation handle is live"))
}

#[test]
fn test_splay_navigation_matches_wine_predecessor_and_successor_arrays() {
    let (tree, node_ids) = seven_node_tree();
    assert_topology(&tree, &node_ids, 3, &BALANCED_CHILDREN);

    let expected_subtree_predecessors = [None, Some(0), None, Some(2), None, Some(4), None];
    let expected_subtree_successors = [None, Some(2), None, Some(4), None, Some(6), None];
    let expected_real_predecessors = [None, Some(0), Some(1), Some(2), Some(3), Some(4), Some(5)];
    let expected_real_successors = [Some(1), Some(2), Some(3), Some(4), Some(5), Some(6), None];

    for (node_index, node_id) in node_ids.iter().enumerate() {
        assert_eq!(
            value_of(
                &tree,
                tree.subtree_predecessor(node_id)
                    .expect("subtree predecessor accepts a live node")
            ),
            expected_subtree_predecessors[node_index],
            "subtree predecessor of node {node_index}"
        );
        assert_eq!(
            value_of(
                &tree,
                tree.subtree_successor(node_id)
                    .expect("subtree successor accepts a live node")
            ),
            expected_subtree_successors[node_index],
            "subtree successor of node {node_index}"
        );
        assert_eq!(
            value_of(
                &tree,
                tree.real_predecessor(node_id)
                    .expect("real predecessor accepts a live node")
            ),
            expected_real_predecessors[node_index],
            "real predecessor of node {node_index}"
        );
        assert_eq!(
            value_of(
                &tree,
                tree.real_successor(node_id)
                    .expect("real successor accepts a live node")
            ),
            expected_real_successors[node_index],
            "real successor of node {node_index}"
        );
    }
    assert_topology(&tree, &node_ids, 3, &BALANCED_CHILDREN);
}

#[test]
fn test_splay_matches_wine_parent_and_child_topologies() {
    for (expected_root, expected_children) in EXPECTED_SPLAY_CHILDREN.iter().enumerate() {
        let (mut tree, node_ids) = seven_node_tree();
        let root_id = tree
            .splay(&node_ids[expected_root])
            .expect("every Wine test node can be splayed");
        assert_eq!(root_id, node_ids[expected_root]);
        assert_topology(&tree, &node_ids, expected_root, expected_children);
    }
}

#[test]
fn test_splay_delete_no_splay_matches_wine_topologies() {
    for (removed_index, expected_children) in EXPECTED_DELETE_NO_SPLAY_CHILDREN.iter().enumerate() {
        let (mut tree, node_ids) = seven_node_tree();
        let removed_value = tree
            .delete_no_splay(&node_ids[removed_index])
            .expect("every Wine test node can be removed without splaying");
        assert_eq!(
            removed_value,
            i32::try_from(removed_index).expect("node index is below seven")
        );
        assert_deletion_topology(
            &tree,
            &node_ids,
            removed_index,
            EXPECTED_DELETE_NO_SPLAY_ROOTS[removed_index],
            expected_children,
        );
    }
}

#[test]
fn test_splay_delete_matches_wine_topologies() {
    for (removed_index, expected_children) in EXPECTED_DELETE_CHILDREN.iter().enumerate() {
        let (mut tree, node_ids) = seven_node_tree();
        let (removed_value, returned_root) = tree
            .delete(&node_ids[removed_index])
            .expect("every Wine test node can be deleted");
        assert_eq!(
            removed_value,
            i32::try_from(removed_index).expect("node index is below seven")
        );
        assert_eq!(returned_root, tree.root(), "delete returns the new root");
        assert_deletion_topology(
            &tree,
            &node_ids,
            removed_index,
            EXPECTED_DELETE_ROOTS[removed_index],
            expected_children,
        );
    }
}

#[test]
fn test_splay_deletion_handles_empty_tree_and_reused_slots() {
    let mut tree = SplayTree::<i32>::default();
    let first_id = tree.insert_root(7).expect("the tree is empty");
    assert_eq!(
        tree.delete_no_splay(&first_id)
            .expect("the single root can be deleted without splaying"),
        7
    );
    assert_eq!(tree.root(), None, "deleting the only node clears the root");
    assert_eq!(tree.len(), 0, "deleting the only node clears the length");
    assert_eq!(
        tree.delete_no_splay(&first_id),
        Err(SplayTreeError::InvalidNodeId),
        "a removed node cannot be deleted again"
    );

    let second_id = tree
        .insert_root(8)
        .expect("an empty tree accepts a new root");
    assert_ne!(
        first_id, second_id,
        "slot reuse advances the node generation"
    );
    assert_eq!(
        tree.get(&first_id),
        Err(SplayTreeError::InvalidNodeId),
        "the old handle remains stale after slot reuse"
    );
    let (removed_value, returned_root) = tree
        .delete(&second_id)
        .expect("the single root can be deleted with splaying semantics");
    assert_eq!(removed_value, 8);
    assert_eq!(
        returned_root, None,
        "deleting the only root returns no root"
    );
    assert_eq!(
        tree.delete(&second_id),
        Err(SplayTreeError::InvalidNodeId),
        "RtlDelete semantics reject a stale handle"
    );
}

#[test]
fn test_splay_deletion_replaces_single_child_links() {
    let mut no_splay_root_tree = SplayTree::new();
    let no_splay_root_id = no_splay_root_tree
        .insert_root(2)
        .expect("the tree is empty");
    let no_splay_right_child = no_splay_root_tree
        .insert_child(&no_splay_root_id, SplayChildSide::Right, 3)
        .expect("the right child position is empty");
    assert_eq!(
        no_splay_root_tree
            .delete_no_splay(&no_splay_root_id)
            .expect("the root with one right child can be removed"),
        2
    );
    assert_eq!(
        no_splay_root_tree.root(),
        Some(no_splay_right_child.clone()),
        "the only child replaces the removed root"
    );
    assert_eq!(
        no_splay_root_tree
            .parent(&no_splay_right_child)
            .expect("the replacement root is live"),
        None
    );

    let mut splay_root_tree = SplayTree::new();
    let splay_root_id = splay_root_tree.insert_root(2).expect("the tree is empty");
    let splay_left_child = splay_root_tree
        .insert_child(&splay_root_id, SplayChildSide::Left, 1)
        .expect("the left child position is empty");
    let (removed_root_value, returned_root) = splay_root_tree
        .delete(&splay_root_id)
        .expect("the root with one left child can be deleted");
    assert_eq!(removed_root_value, 2);
    assert_eq!(returned_root, Some(splay_left_child.clone()));
    assert_eq!(splay_root_tree.root(), Some(splay_left_child.clone()));
    assert_eq!(
        splay_root_tree
            .parent(&splay_left_child)
            .expect("the replacement root is live"),
        None
    );

    let mut no_splay_nonroot_tree = SplayTree::new();
    let no_splay_parent = no_splay_nonroot_tree
        .insert_root(3)
        .expect("the tree is empty");
    let no_splay_target = no_splay_nonroot_tree
        .insert_child(&no_splay_parent, SplayChildSide::Left, 2)
        .expect("the parent's left position is empty");
    let no_splay_left_child = no_splay_nonroot_tree
        .insert_child(&no_splay_target, SplayChildSide::Left, 1)
        .expect("the target's left position is empty");
    let no_splay_parent_right_child = no_splay_nonroot_tree
        .insert_child(&no_splay_parent, SplayChildSide::Right, 4)
        .expect("the parent's right position is empty");
    assert_eq!(
        no_splay_nonroot_tree
            .delete_no_splay(&no_splay_target)
            .expect("a non-root node with one child can be removed"),
        2
    );
    assert_eq!(
        no_splay_nonroot_tree.children(&no_splay_parent),
        Ok((
            Some(no_splay_left_child.clone()),
            Some(no_splay_parent_right_child.clone())
        )),
        "the child replaces the removed non-root node"
    );
    assert_eq!(
        no_splay_nonroot_tree.parent(&no_splay_left_child),
        Ok(Some(no_splay_parent.clone()))
    );

    let mut splay_nonroot_tree = SplayTree::new();
    let splay_parent = splay_nonroot_tree
        .insert_root(3)
        .expect("the tree is empty");
    let splay_target = splay_nonroot_tree
        .insert_child(&splay_parent, SplayChildSide::Right, 4)
        .expect("the parent's right position is empty");
    let splay_right_child = splay_nonroot_tree
        .insert_child(&splay_target, SplayChildSide::Right, 5)
        .expect("the target's right position is empty");
    let (removed_nonroot_value, returned_nonroot_root) = splay_nonroot_tree
        .delete(&splay_target)
        .expect("a non-root node with one child can be deleted");
    assert_eq!(removed_nonroot_value, 4);
    assert_eq!(returned_nonroot_root, Some(splay_parent.clone()));
    assert_eq!(splay_nonroot_tree.root(), Some(splay_parent.clone()));
    assert_eq!(
        splay_nonroot_tree.children(&splay_parent),
        Ok((None, Some(splay_right_child.clone())))
    );
    assert_eq!(
        splay_nonroot_tree.parent(&splay_right_child),
        Ok(Some(splay_parent))
    );
}

#[test]
fn test_splay_rejects_occupied_positions_and_foreign_handles() {
    let empty_tree = SplayTree::<i32>::default();
    assert!(empty_tree.is_empty(), "a default tree starts empty");
    assert_eq!(empty_tree.len(), 0, "an empty tree has no nodes");
    assert_eq!(empty_tree.root(), None, "an empty tree has no root");

    let (mut tree, node_ids) = seven_node_tree();
    assert_eq!(
        tree.insert_root(8),
        Err(SplayTreeError::RootAlreadyOccupied),
        "a second root insertion is rejected"
    );
    assert_eq!(
        tree.insert_child(&node_ids[3], SplayChildSide::Left, 8),
        Err(SplayTreeError::PositionOccupied {
            side: SplayChildSide::Left,
        }),
        "an occupied child position is rejected"
    );

    let mut foreign_tree = SplayTree::new();
    let foreign_id = foreign_tree
        .insert_root(99)
        .expect("the foreign tree is empty");
    assert_eq!(
        tree.get(&foreign_id),
        Err(SplayTreeError::InvalidNodeId),
        "value lookup rejects a foreign handle"
    );
    assert_eq!(
        tree.parent(&foreign_id),
        Err(SplayTreeError::InvalidNodeId),
        "parent lookup rejects a foreign handle"
    );
    assert_eq!(
        tree.children(&foreign_id),
        Err(SplayTreeError::InvalidNodeId),
        "child lookup rejects a foreign handle"
    );
    assert_eq!(
        tree.subtree_predecessor(&foreign_id),
        Err(SplayTreeError::InvalidNodeId),
        "subtree predecessor rejects a foreign handle"
    );
    assert_eq!(
        tree.subtree_successor(&foreign_id),
        Err(SplayTreeError::InvalidNodeId),
        "subtree successor rejects a foreign handle"
    );
    assert_eq!(
        tree.real_predecessor(&foreign_id),
        Err(SplayTreeError::InvalidNodeId),
        "real predecessor rejects a foreign handle"
    );
    assert_eq!(
        tree.real_successor(&foreign_id),
        Err(SplayTreeError::InvalidNodeId),
        "real successor rejects a foreign handle"
    );
    assert_eq!(
        tree.splay(&foreign_id),
        Err(SplayTreeError::InvalidNodeId),
        "splaying rejects a foreign handle"
    );
    assert_eq!(
        tree.delete_no_splay(&foreign_id),
        Err(SplayTreeError::InvalidNodeId),
        "no-splay deletion rejects a foreign handle"
    );
    assert_eq!(
        tree.delete(&foreign_id),
        Err(SplayTreeError::InvalidNodeId),
        "splaying deletion rejects a foreign handle"
    );
    assert_eq!(
        SplayTreeError::InvalidNodeId.to_string(),
        "node id does not name a live node in this tree"
    );
    assert_eq!(
        SplayTreeError::RootAlreadyOccupied.to_string(),
        "the tree root is already occupied"
    );
    assert_eq!(
        SplayTreeError::PositionOccupied {
            side: SplayChildSide::Right,
        }
        .to_string(),
        "the right child position is already occupied"
    );

    assert_topology(&tree, &node_ids, 3, &BALANCED_CHILDREN);
}
