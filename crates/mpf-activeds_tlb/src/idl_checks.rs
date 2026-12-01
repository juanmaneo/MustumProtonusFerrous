//! Checks the public enum tables and lookups against the twelve enum blocks in Wine's
//! `include/iads.idl`, included by `dlls/activeds.tlb/activeds_tlb.idl`.
//!
//! The port exposes those enum constants and tables, but not the IDL's interface or coclass
//! metadata. These expected rows preserve the complete IDL order and value for every enumerator.

use super::*;

/// `(table name, `(member name, value)` rows)` in IDL declaration order.
const IDL_ENUMS: &[(&str, &[(&str, u32)])] = &[
    (
        "ADS_RIGHTS_ENUM",
        &[
            ("ADS_RIGHT_DS_CREATE_CHILD", 0x00000001),
            ("ADS_RIGHT_DS_DELETE_CHILD", 0x00000002),
            ("ADS_RIGHT_ACTRL_DS_LIST", 0x00000004),
            ("ADS_RIGHT_DS_SELF", 0x00000008),
            ("ADS_RIGHT_DS_READ_PROP", 0x00000010),
            ("ADS_RIGHT_DS_WRITE_PROP", 0x00000020),
            ("ADS_RIGHT_DS_DELETE_TREE", 0x00000040),
            ("ADS_RIGHT_DS_LIST_OBJECT", 0x00000080),
            ("ADS_RIGHT_DS_CONTROL_ACCESS", 0x00000100),
            ("ADS_RIGHT_DELETE", 0x00010000),
            ("ADS_RIGHT_READ_CONTROL", 0x00020000),
            ("ADS_RIGHT_WRITE_DAC", 0x00040000),
            ("ADS_RIGHT_WRITE_OWNER", 0x00080000),
            ("ADS_RIGHT_SYNCHRONIZE", 0x00100000),
            ("ADS_RIGHT_ACCESS_SYSTEM_SECURITY", 0x00200000),
            ("ADS_RIGHT_GENERIC_ALL", 0x10000000),
            ("ADS_RIGHT_GENERIC_EXECUTE", 0x20000000),
            ("ADS_RIGHT_GENERIC_WRITE", 0x40000000),
            ("ADS_RIGHT_GENERIC_READ", 0x80000000),
        ],
    ),
    (
        "ADS_AUTHENTICATION_ENUM",
        &[
            ("ADS_SECURE_AUTHENTICATION", 0x1),
            ("ADS_USE_ENCRYPTION", 0x2),
            ("ADS_USE_SSL", 0x2),
            ("ADS_READONLY_SERVER", 0x4),
            ("ADS_PROMPT_CREDENTIALS", 0x8),
            ("ADS_NO_AUTHENTICATION", 0x10),
            ("ADS_FAST_BIND", 0x20),
            ("ADS_USE_SIGNING", 0x40),
            ("ADS_USE_SEALING", 0x80),
            ("ADS_USE_DELEGATION", 0x100),
            ("ADS_SERVER_BIND", 0x200),
            ("ADS_NO_REFERRAL_CHASING", 0x400),
            ("ADS_AUTH_RESERVED", 0x80000000),
        ],
    ),
    (
        "ADS_SEARCHPREF_ENUM",
        &[
            ("ADS_SEARCHPREF_ASYNCHRONOUS", 0),
            ("ADS_SEARCHPREF_DEREF_ALIASES", 1),
            ("ADS_SEARCHPREF_SIZE_LIMIT", 2),
            ("ADS_SEARCHPREF_TIME_LIMIT", 3),
            ("ADS_SEARCHPREF_ATTRIBTYPES_ONLY", 4),
            ("ADS_SEARCHPREF_SEARCH_SCOPE", 5),
            ("ADS_SEARCHPREF_TIMEOUT", 6),
            ("ADS_SEARCHPREF_PAGESIZE", 7),
            ("ADS_SEARCHPREF_PAGED_TIME_LIMIT", 8),
            ("ADS_SEARCHPREF_CHASE_REFERRALS", 9),
            ("ADS_SEARCHPREF_SORT_ON", 10),
            ("ADS_SEARCHPREF_CACHE_RESULTS", 11),
            ("ADS_SEARCHPREF_DIRSYNC", 12),
            ("ADS_SEARCHPREF_TOMBSTONE", 13),
            ("ADS_SEARCHPREF_VLV", 14),
            ("ADS_SEARCHPREF_ATTRIBUTE_QUERY", 15),
            ("ADS_SEARCHPREF_SECURITY_MASK", 16),
            ("ADS_SEARCHPREF_DIRSYNC_FLAG", 17),
            ("ADS_SEARCHPREF_EXTENDED_DN", 18),
        ],
    ),
    (
        "ADS_CHASE_REFERRALS_ENUM",
        &[
            ("ADS_CHASE_REFERRALS_NEVER", 0),
            ("ADS_CHASE_REFERRALS_SUBORDINATE", 0x20),
            ("ADS_CHASE_REFERRALS_EXTERNAL", 0x40),
            ("ADS_CHASE_REFERRALS_ALWAYS", 0x60),
        ],
    ),
    (
        "ADS_STATUSENUM",
        &[
            ("ADS_STATUS_S_OK", 0),
            ("ADS_STATUS_INVALID_SEARCHPREF", 1),
            ("ADS_STATUS_INVALID_SEARCHPREFVALUE", 2),
        ],
    ),
    (
        "ADSTYPEENUM",
        &[
            ("ADSTYPE_INVALID", 0),
            ("ADSTYPE_DN_STRING", 1),
            ("ADSTYPE_CASE_EXACT_STRING", 2),
            ("ADSTYPE_CASE_IGNORE_STRING", 3),
            ("ADSTYPE_PRINTABLE_STRING", 4),
            ("ADSTYPE_NUMERIC_STRING", 5),
            ("ADSTYPE_BOOLEAN", 6),
            ("ADSTYPE_INTEGER", 7),
            ("ADSTYPE_OCTET_STRING", 8),
            ("ADSTYPE_UTC_TIME", 9),
            ("ADSTYPE_LARGE_INTEGER", 10),
            ("ADSTYPE_PROV_SPECIFIC", 11),
            ("ADSTYPE_OBJECT_CLASS", 12),
            ("ADSTYPE_CASEIGNORE_LIST", 13),
            ("ADSTYPE_OCTET_LIST", 14),
            ("ADSTYPE_PATH", 15),
            ("ADSTYPE_POSTALADDRESS", 16),
            ("ADSTYPE_TIMESTAMP", 17),
            ("ADSTYPE_BACKLINK", 18),
            ("ADSTYPE_TYPEDNAME", 19),
            ("ADSTYPE_HOLD", 20),
            ("ADSTYPE_NETADDRESS", 21),
            ("ADSTYPE_REPLICAPOINTER", 22),
            ("ADSTYPE_FAXNUMBER", 23),
            ("ADSTYPE_EMAIL", 24),
            ("ADSTYPE_NT_SECURITY_DESCRIPTOR", 25),
            ("ADSTYPE_UNKNOWN", 26),
            ("ADSTYPE_DN_WITH_BINARY", 27),
            ("ADSTYPE_DN_WITH_STRING", 28),
        ],
    ),
    (
        "ADS_SCOPEENUM",
        &[
            ("ADS_SCOPE_BASE", 0),
            ("ADS_SCOPE_ONELEVEL", 1),
            ("ADS_SCOPE_SUBTREE", 2),
        ],
    ),
    (
        "ADS_PASSWORD_ENCODING_ENUM",
        &[
            ("ADS_PASSWORD_ENCODE_REQUIRE_SSL", 0),
            ("ADS_PASSWORD_ENCODE_CLEAR", 1),
        ],
    ),
    (
        "ADS_OPTION_ENUM",
        &[
            ("ADS_OPTION_SERVERNAME", 0),
            ("ADS_OPTION_REFERRALS", 1),
            ("ADS_OPTION_PAGE_SIZE", 2),
            ("ADS_OPTION_SECURITY_MASK", 3),
            ("ADS_OPTION_MUTUAL_AUTH_STATUS", 4),
            ("ADS_OPTION_QUOTA", 5),
            ("ADS_OPTION_PASSWORD_PORTNUMBER", 6),
            ("ADS_OPTION_PASSWORD_METHOD", 7),
            ("ADS_OPTION_ACCUMULATIVE_MODIFICATION", 8),
            ("ADS_OPTION_SKIP_SID_LOOKUP", 9),
        ],
    ),
    (
        "ADS_SECURITY_INFO_ENUM",
        &[
            ("ADS_SECURITY_INFO_OWNER", 0x1),
            ("ADS_SECURITY_INFO_GROUP", 0x2),
            ("ADS_SECURITY_INFO_DACL", 0x4),
            ("ADS_SECURITY_INFO_SACL", 0x8),
        ],
    ),
    (
        "ADS_SETTYPE_ENUM",
        &[
            ("ADS_SETTYPE_FULL", 1),
            ("ADS_SETTYPE_PROVIDER", 2),
            ("ADS_SETTYPE_SERVER", 3),
            ("ADS_SETTYPE_DN", 4),
        ],
    ),
    (
        "ADS_FORMAT_ENUM",
        &[
            ("ADS_FORMAT_WINDOWS", 1),
            ("ADS_FORMAT_WINDOWS_NO_SERVER", 2),
            ("ADS_FORMAT_WINDOWS_DN", 3),
            ("ADS_FORMAT_WINDOWS_PARENT", 4),
            ("ADS_FORMAT_X500", 5),
            ("ADS_FORMAT_X500_NO_SERVER", 6),
            ("ADS_FORMAT_X500_DN", 7),
            ("ADS_FORMAT_X500_PARENT", 8),
            ("ADS_FORMAT_SERVER", 9),
            ("ADS_FORMAT_PROVIDER", 10),
            ("ADS_FORMAT_LEAF", 11),
        ],
    ),
];

#[test]
fn public_enum_tables_and_lookups_match_the_idl() {
    let public_enums: &[(&str, &[Member])] = &[
        ("ADS_RIGHTS_ENUM", ADS_RIGHTS_ENUM),
        ("ADS_AUTHENTICATION_ENUM", ADS_AUTHENTICATION_ENUM),
        ("ADS_SEARCHPREF_ENUM", ADS_SEARCHPREF_ENUM),
        ("ADS_CHASE_REFERRALS_ENUM", ADS_CHASE_REFERRALS_ENUM),
        ("ADS_STATUSENUM", ADS_STATUSENUM),
        ("ADSTYPEENUM", ADSTYPEENUM),
        ("ADS_SCOPEENUM", ADS_SCOPEENUM),
        ("ADS_PASSWORD_ENCODING_ENUM", ADS_PASSWORD_ENCODING_ENUM),
        ("ADS_OPTION_ENUM", ADS_OPTION_ENUM),
        ("ADS_SECURITY_INFO_ENUM", ADS_SECURITY_INFO_ENUM),
        ("ADS_SETTYPE_ENUM", ADS_SETTYPE_ENUM),
        ("ADS_FORMAT_ENUM", ADS_FORMAT_ENUM),
    ];

    assert_eq!(public_enums.len(), IDL_ENUMS.len());
    for ((table_name, members), (expected_table_name, expected_members)) in
        public_enums.iter().zip(IDL_ENUMS)
    {
        assert_eq!(table_name, expected_table_name);
        assert_eq!(members.len(), expected_members.len(), "{table_name}");

        for (index, (member, (expected_name, expected_value))) in
            members.iter().zip(*expected_members).enumerate()
        {
            assert_eq!(member.name, *expected_name, "{table_name}[{index}] name");
            assert_eq!(
                member.value, *expected_value,
                "{table_name}.{expected_name}"
            );
            assert_eq!(
                member_value(members, expected_name),
                Some(*expected_value),
                "{table_name}.{expected_name} lookup"
            );

            let first_name_for_value = expected_members
                .iter()
                .find(|(_, value)| value == expected_value)
                .map(|(name, _)| *name);
            assert_eq!(
                member_name(members, *expected_value),
                first_name_for_value,
                "{table_name} value {expected_value:#x} lookup"
            );
        }
    }
}
