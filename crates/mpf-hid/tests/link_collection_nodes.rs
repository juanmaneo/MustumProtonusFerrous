use mpf_hid::{
    get_caps, get_link_collection_nodes, LinkCollectionError, LinkCollectionNode, PreparsedData,
};

fn device(nodes: Vec<LinkCollectionNode>) -> PreparsedData {
    PreparsedData {
        link_collection_nodes: nodes,
        ..PreparsedData::default()
    }
}

fn application() -> LinkCollectionNode {
    LinkCollectionNode {
        link_usage_page: 1,
        link_usage: 4,
        parent: 0,
        number_of_children: 1,
        next_sibling: 0,
        first_child: 1,
        collection_type: 1,
    }
}

fn physical() -> LinkCollectionNode {
    LinkCollectionNode {
        link_usage_page: 1,
        link_usage: 0x30,
        parent: 0,
        number_of_children: 0,
        next_sibling: 0,
        first_child: 0,
        collection_type: 0,
    }
}

#[test]
fn nodes_are_copied_in_descriptor_order() {
    let p = device(vec![application(), physical()]);
    let mut out = [LinkCollectionNode::default(); 2];
    assert_eq!(
        get_link_collection_nodes(&p, &mut out),
        Ok(2),
        "two nodes should be reported as two"
    );
    assert_eq!(
        out,
        [application(), physical()],
        "nodes should keep their order"
    );
}

#[test]
fn collection_type_is_truncated_to_wines_eight_bit_field() {
    let p = device(vec![LinkCollectionNode {
        collection_type: 0x1ab,
        ..application()
    }]);
    let mut out = [LinkCollectionNode::default(); 1];
    get_link_collection_nodes(&p, &mut out).expect("one output slot should hold one node");
    assert_eq!(
        out[0].collection_type, 0xab,
        "only the low eight bits should reach CollectionType"
    );
}

#[test]
fn larger_output_gets_the_count_and_leaves_the_rest_untouched() {
    let p = device(vec![application(), physical()]);
    let mut out = [LinkCollectionNode::default(); 4];
    assert_eq!(
        get_link_collection_nodes(&p, &mut out),
        Ok(2),
        "a larger output should still report the node count"
    );
    assert_eq!(
        out[2..],
        [LinkCollectionNode::default(); 2],
        "slots past the node count should not be written"
    );
}

#[test]
fn short_output_is_too_small_and_nothing_is_written() {
    let p = device(vec![application(), physical()]);
    let mut out = [LinkCollectionNode::default(); 1];
    assert_eq!(
        get_link_collection_nodes(&p, &mut out),
        Err(LinkCollectionError::BufferTooSmall { required: 2 }),
        "one slot for two nodes should be BUFFER_TOO_SMALL"
    );
    assert_eq!(
        out[0],
        LinkCollectionNode::default(),
        "no partial list should be written when the output is too small"
    );
}

#[test]
fn too_small_error_maps_to_the_c_status_and_displays() {
    let err = LinkCollectionError::BufferTooSmall { required: 2 };
    assert_eq!(
        err.status(),
        mpf_hid::HIDP_STATUS_BUFFER_TOO_SMALL,
        "the error should map to HIDP_STATUS_BUFFER_TOO_SMALL"
    );
    assert!(
        err.to_string().contains('2'),
        "the message should name the required count"
    );
}

#[test]
fn device_without_nodes_reports_zero() {
    let p = device(Vec::new());
    let mut out: [LinkCollectionNode; 0] = [];
    assert_eq!(
        get_link_collection_nodes(&p, &mut out),
        Ok(0),
        "a device without link collections should report zero nodes"
    );
}

#[test]
fn get_caps_clamps_an_oversized_node_count_to_u16_max() {
    let p = device(vec![
        LinkCollectionNode::default();
        usize::from(u16::MAX) + 1
    ]);
    assert_eq!(
        get_caps(&p).number_link_collection_nodes,
        u16::MAX,
        "a node count beyond the USHORT range should be clamped, not wrapped"
    );
}

#[test]
fn get_caps_reports_the_node_count() {
    let p = device(vec![application(), physical()]);
    assert_eq!(
        get_caps(&p).number_link_collection_nodes,
        2,
        "HidP_GetCaps should count the link collection nodes"
    );
}
