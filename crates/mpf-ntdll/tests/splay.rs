//! Integration tests for the caller-positioned splay-tree API.
//!
//! The seven-node shape and expected predecessor, successor, and splay results
//! follow Wine's `test_RtlSubtreePredecessor`, `test_RtlSubtreeSuccessor`,
//! `test_RtlRealPredecessor`, `test_RtlRealSuccessor`, and `test_RtlSplay`.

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
