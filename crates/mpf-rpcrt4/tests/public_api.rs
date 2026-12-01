use mpf_rpcrt4::i_rpc_map_win32_status;

#[test]
fn maps_win32_rpc_statuses_through_the_public_api() {
    assert_eq!(i_rpc_map_win32_status(5), 0xc000_0022);
    assert_eq!(i_rpc_map_win32_status(0x6a4), 0xc002_0001);
    assert_eq!(i_rpc_map_win32_status(0x6f7), 0xc003_000c);
    assert_eq!(i_rpc_map_win32_status(0x1234), 0x1234);
    assert_eq!(i_rpc_map_win32_status(0xc000_0022), 0xc000_0022);
}
