use mpf_advpack::*;
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[test]
fn extraction_selection_counts_cabinet_nodes_not_unique_requests() {
    let mut nodes = vec![
        CabinetFile {
            name: b"ONE.txt".to_vec(),
            extract: true,
        },
        CabinetFile {
            name: b"two.txt".to_vec(),
            extract: false,
        },
        CabinetFile {
            name: b"other".to_vec(),
            extract: true,
        },
    ];
    assert_eq!(
        select_cabinet_files(Some(b"one.txt:two.txt"), &mut nodes),
        Ok(())
    );
    assert_eq!(
        nodes.iter().map(|n| n.extract).collect::<Vec<_>>(),
        [true, false, false]
    );
    assert_eq!(
        select_cabinet_files(Some(b"one.txt:one.txt"), &mut nodes),
        Err(AdvpackError::Failed)
    );
    for list in [b"".as_slice(), b"a", b"one.txt::two.txt", b"missing"] {
        assert_eq!(
            select_cabinet_files(Some(list), &mut nodes),
            Err(AdvpackError::Failed)
        );
    }
    let before = nodes.clone();
    assert_eq!(select_cabinet_files(None, &mut nodes), Ok(()));
    assert_eq!(nodes, before);
    let mut duplicates = vec![
        CabinetFile {
            name: b"one".to_vec(),
            extract: true
        };
        2
    ];
    assert_eq!(
        select_cabinet_files(Some(b"one:one"), &mut duplicates),
        Ok(())
    );
}

#[test]
fn del_node_checks_empty_names_but_does_not_invent_flag_semantics() {
    for filename in [None, Some(w("")), Some(w("\0hidden"))] {
        assert_eq!(
            del_node_with(filename.as_deref(), 15, |_, _| panic!("no deletion")),
            Err(AdvpackError::Failed)
        );
    }
    let result = del_node_with(Some(&w("file\0ignored")), 15, |name, flags| {
        assert_eq!(name, w("file"));
        assert_eq!(flags, 15);
        Err(AdvpackError::Failed)
    });
    assert_eq!(result, Err(AdvpackError::Failed));
    assert_eq!(
        del_node_rundll32_with(&w(",4"), |_, _| panic!("no deletion")),
        Err(AdvpackError::Failed)
    );
    assert_eq!(
        del_node_rundll32_with(&w("\"a,b\",-2"), |name, flags| {
            assert_eq!(name, w("a,b"));
            assert_eq!(flags, (-2i32) as u32);
            Ok(())
        }),
        Ok(())
    );
}
