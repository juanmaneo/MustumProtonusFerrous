//! Typed-error and `DsRoleFreeMemory` behaviour of the public API.

use mpf_dsrole::*;

fn wide(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

fn query(domain_name: &[u16]) -> Query<'_> {
    Query {
        has_buffer: true,
        info_level: PRIMARY_DOMAIN_INFO_BASIC,
        policy_open: true,
        alloc_ok: true,
        pointer_size: 8,
        domain_name,
    }
}

#[test]
fn error_codes_match_win32() {
    assert_eq!(
        DsRoleError::InvalidParameter.win32_code(),
        ERROR_INVALID_PARAMETER
    );
    assert_eq!(
        DsRoleError::CallNotImplemented.win32_code(),
        ERROR_CALL_NOT_IMPLEMENTED
    );
    assert_eq!(DsRoleError::OutOfMemory.win32_code(), ERROR_OUTOFMEMORY);
}

#[test]
fn try_route_reports_typed_errors() {
    assert_eq!(
        try_route(false, 1),
        Err(DsRoleError::InvalidParameter),
        "a missing buffer must be ERROR_INVALID_PARAMETER"
    );
    assert_eq!(
        try_route(true, 4),
        Err(DsRoleError::InvalidParameter),
        "level 4 is outside the enum and must be ERROR_INVALID_PARAMETER"
    );
    assert_eq!(try_route(true, 1), Ok(InfoRoute::Basic));
}

#[test]
fn try_get_maps_each_failure() {
    let domain = wide("WORKGROUP");
    let cases = [
        (
            Query {
                has_buffer: false,
                ..query(&domain)
            },
            DsRoleError::InvalidParameter,
        ),
        (
            Query {
                info_level: 3,
                ..query(&domain)
            },
            DsRoleError::CallNotImplemented,
        ),
        (
            Query {
                policy_open: false,
                ..query(&domain)
            },
            DsRoleError::OutOfMemory,
        ),
        (
            Query {
                alloc_ok: false,
                ..query(&domain)
            },
            DsRoleError::OutOfMemory,
        ),
    ];
    for (q, want) in cases {
        assert_eq!(
            try_get_primary_domain_information(&q),
            Err(want),
            "query {q:?} must fail with {want:?}"
        );
    }
}

#[test]
fn try_get_success_returns_buffer() {
    let domain = wide("WORKGROUP");
    let basic = try_get_primary_domain_information(&query(&domain)).expect("basic info");
    assert_eq!(basic.machine_role, ROLE_STANDALONE_WORKSTATION);
    assert_eq!(basic.alloc_size, 68);
    assert_eq!(basic.domain_name_flat, domain);
}

#[test]
fn basic_info_preserves_wine_zero_initialized_fields() {
    let domain = wide("CORP.EXAMPLE");
    let basic = try_get_primary_domain_information(&query(&domain)).expect("basic info");
    assert_eq!(basic.flags, 0, "Wine leaves Flags zero");
    assert_eq!(
        basic.domain_name_dns, None,
        "Wine leaves DomainNameDns null"
    );
    assert_eq!(
        basic.domain_forest_name, None,
        "Wine leaves DomainForestName null"
    );
    assert_eq!(basic.domain_guid, [0; 16], "Wine leaves DomainGuid zero");
}

#[test]
fn win32_form_agrees_with_typed_form() {
    let domain = wide("WORKGROUP");
    let reply = get_primary_domain_information(&Query {
        info_level: 2,
        ..query(&domain)
    });
    assert_eq!(reply.ret, ERROR_CALL_NOT_IMPLEMENTED);
    assert_eq!(reply.buffer, None, "failure must leave *Buffer NULL");
}

#[test]
fn free_memory_accepts_null_and_buffer() {
    free_memory(None);
    let domain = wide("WORKGROUP");
    let basic = try_get_primary_domain_information(&query(&domain)).expect("basic info");
    free_memory(Some(basic));
}
