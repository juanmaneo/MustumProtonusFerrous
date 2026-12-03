use mpf_dssenh::gen_key_alg;

const CALG_DSS_SIGN: u32 = 0x2200;
const CALG_DH_SF: u32 = 0xaa01;
const CALG_DH_EPHEM: u32 = 0xaa02;
const AT_KEYEXCHANGE: u32 = 1;
const AT_SIGNATURE: u32 = 2;

#[test]
fn cpgenkey_normalizes_supported_keyspecs_and_algorithms() {
    let cases = [
        (AT_SIGNATURE, Some(CALG_DSS_SIGN)),
        (CALG_DSS_SIGN, Some(CALG_DSS_SIGN)),
        (AT_KEYEXCHANGE, Some(CALG_DH_SF)),
        (CALG_DH_SF, Some(CALG_DH_SF)),
    ];

    for (input, expected) in cases {
        assert_eq!(gen_key_alg(input), expected, "algorithm ID {input:#x}");
    }
}

#[test]
fn cpgenkey_rejects_unhandled_algorithms() {
    // Wine's generate_key accepts only CALG_DSS_SIGN and CALG_DH_SF after
    // keyspec normalization; its CPGenKey tests also cover CALG_DH_EPHEM.
    for input in [0, CALG_DH_EPHEM, 0xffff_ffff] {
        assert_eq!(gen_key_alg(input), None, "algorithm ID {input:#x}");
    }
}
