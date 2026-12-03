//! The 17 `@ stub` helpers of `netutils.spec`, paired with the function name each one reports.

use mpf_netutils::{
    net_remote_computer_supports, netp_is_computer_name_valid, netp_is_domain_name_valid,
    netp_is_group_name_valid, netp_is_remote, netp_is_remote_name_valid, netp_is_share_name_valid,
    netp_is_unc_computer_name_valid, netp_is_user_name_valid, netpw_list_canonicalize,
    netpw_list_traverse, netpw_name_canonicalize, netpw_name_compare, netpw_name_validate,
    netpw_path_canonicalize, netpw_path_compare, netpw_path_type, StubException,
};

pub type StubHelper = fn() -> StubException;

pub const STUB_ROWS: [(&str, StubHelper); 17] = [
    ("NetRemoteComputerSupports", net_remote_computer_supports),
    ("NetpIsComputerNameValid", netp_is_computer_name_valid),
    ("NetpIsDomainNameValid", netp_is_domain_name_valid),
    ("NetpIsGroupNameValid", netp_is_group_name_valid),
    ("NetpIsRemote", netp_is_remote),
    ("NetpIsRemoteNameValid", netp_is_remote_name_valid),
    ("NetpIsShareNameValid", netp_is_share_name_valid),
    (
        "NetpIsUncComputerNameValid",
        netp_is_unc_computer_name_valid,
    ),
    ("NetpIsUserNameValid", netp_is_user_name_valid),
    ("NetpwListCanonicalize", netpw_list_canonicalize),
    ("NetpwListTraverse", netpw_list_traverse),
    ("NetpwNameCanonicalize", netpw_name_canonicalize),
    ("NetpwNameCompare", netpw_name_compare),
    ("NetpwNameValidate", netpw_name_validate),
    ("NetpwPathCanonicalize", netpw_path_canonicalize),
    ("NetpwPathCompare", netpw_path_compare),
    ("NetpwPathType", netpw_path_type),
];
