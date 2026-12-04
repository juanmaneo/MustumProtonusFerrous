use mpf_dsrole::{
    get_primary_domain_information_into, DsRoleError, PrimaryDomainBasic, Query,
    PRIMARY_DOMAIN_INFO_BASIC,
};

fn query(level: i32) -> Query<'static> {
    Query {
        has_buffer: true,
        info_level: level,
        policy_open: true,
        alloc_ok: true,
        pointer_size: 8,
        domain_name: &[65, 0],
    }
}

fn sentinel() -> PrimaryDomainBasic {
    PrimaryDomainBasic {
        machine_role: 99,
        flags: 0,
        domain_name_flat: vec![66, 0],
        domain_name_dns: None,
        domain_forest_name: None,
        domain_guid: [0; 16],
        alloc_size: 99,
    }
}

#[test]
fn invalid_level_preserves_output() {
    let mut output = Some(sentinel());
    assert_eq!(
        get_primary_domain_information_into(&query(0), &mut output),
        Err(DsRoleError::InvalidParameter),
        "invalid level must fail"
    );
    assert_eq!(
        output,
        Some(sentinel()),
        "invalid level must leave output unchanged"
    );
}

#[test]
fn missing_buffer_preserves_output() {
    let mut output = Some(sentinel());
    let missing = Query {
        has_buffer: false,
        ..query(PRIMARY_DOMAIN_INFO_BASIC)
    };
    assert_eq!(
        get_primary_domain_information_into(&missing, &mut output),
        Err(DsRoleError::InvalidParameter),
        "missing buffer must fail"
    );
    assert_eq!(
        output,
        Some(sentinel()),
        "missing buffer must not touch output"
    );
}

#[test]
fn valid_unimplemented_level_clears_output() {
    let mut output = Some(sentinel());
    assert_eq!(
        get_primary_domain_information_into(&query(2), &mut output),
        Err(DsRoleError::CallNotImplemented),
        "level 2 must be unimplemented"
    );
    assert_eq!(
        output, None,
        "valid level must clear output before dispatch"
    );
}

#[test]
fn policy_failure_clears_output() {
    let mut output = Some(sentinel());
    assert_eq!(
        get_primary_domain_information_into(
            &Query {
                policy_open: false,
                ..query(PRIMARY_DOMAIN_INFO_BASIC)
            },
            &mut output
        ),
        Err(DsRoleError::OutOfMemory),
        "policy failure must map to out of memory"
    );
    assert_eq!(output, None, "policy failure must clear output");
}

#[test]
fn allocation_failure_clears_output() {
    let mut output = Some(sentinel());
    let allocation_failure = Query {
        alloc_ok: false,
        ..query(PRIMARY_DOMAIN_INFO_BASIC)
    };
    assert_eq!(
        get_primary_domain_information_into(&allocation_failure, &mut output),
        Err(DsRoleError::OutOfMemory),
        "HeapAlloc failure maps to ERROR_OUTOFMEMORY"
    );
    assert_eq!(output, None, "allocation failure leaves *Buffer NULL");
}

#[test]
fn successful_query_replaces_output() {
    let mut output = Some(sentinel());
    get_primary_domain_information_into(&query(PRIMARY_DOMAIN_INFO_BASIC), &mut output)
        .expect("basic query should succeed");
    assert_eq!(
        output
            .expect("basic query should set output")
            .domain_name_flat,
        vec![65, 0],
        "success must write the domain name"
    );
}
