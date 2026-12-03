//! Oracle-derived test vectors for the ported atlthunk encoders.
//!
//! Rows are copied verbatim from the outputs of `target/tmp/mpf-atlthunk/verify/`
//! (`x64.txt`, `i386.txt`, `a64.txt`), which come from compiling the
//! `alloc_thunk_pool()` loop body of `dlls/atlthunk/atlthunk.c` with
//! `harness.c` once per architecture macro. Each output line gives the slot
//! index, the thunk address, the addresses of its `arg` and `proc` fields, and
//! the bytes the loop wrote. The rows below are indices 0, 1, 2, 3, 100 and the
//! last slot of each pool. `run.log` in the same directory reports the full
//! comparison: 844 rows (315 + 273 + 256), 0 mismatches.
//!
//! The `pool sizes` line of the same run is checked by `pool_sizes_match_oracle`.

use super::*;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn pool_sizes_match_oracle() {
    // pool sizes x86_64=315 i386=273 aarch64=256
    assert_eq!(pool_capacity(13), 315);
    assert_eq!(pool_capacity(15), 273);
    assert_eq!(pool_capacity(16), 256);
}

#[test]
fn oracle_x86_64_rows() {
    let rows: [(u64, u64, u64, &str); 6] = [
        (
            0x7e28_117e_1000,
            0x7e28_117e_2018,
            0x7e28_117e_2010,
            "488b0d11100000ff2503100000",
        ),
        (
            0x7e28_117e_100d,
            0x7e28_117e_2030,
            0x7e28_117e_2028,
            "488b0d1c100000ff250e100000",
        ),
        (
            0x7e28_117e_101a,
            0x7e28_117e_2048,
            0x7e28_117e_2040,
            "488b0d27100000ff2519100000",
        ),
        (
            0x7e28_117e_1027,
            0x7e28_117e_2060,
            0x7e28_117e_2058,
            "488b0d32100000ff2524100000",
        ),
        (
            0x7e28_117e_1514,
            0x7e28_117e_2978,
            0x7e28_117e_2970,
            "488b0d5d140000ff254f140000",
        ),
        (
            0x7e28_117e_1ff2,
            0x7e28_117e_3d88,
            0x7e28_117e_3d80,
            "488b0d8f1d0000ff25811d0000",
        ),
    ];
    for (thunk, arg, proc_, expected) in rows {
        assert_eq!(hex(&encode_x86_64(thunk, arg, proc_)), expected);
    }
}

#[test]
fn oracle_i386_rows() {
    let rows: [(u64, u64, &str); 6] = [
        (0xba3c_1018, 0xba3c_1010, "a118103cba89442404ff2510103cba"),
        (0xba3c_1030, 0xba3c_1028, "a130103cba89442404ff2528103cba"),
        (0xba3c_1048, 0xba3c_1040, "a148103cba89442404ff2540103cba"),
        (0xba3c_1060, 0xba3c_1058, "a160103cba89442404ff2558103cba"),
        (0xba3c_1978, 0xba3c_1970, "a178193cba89442404ff2570193cba"),
        (0xba3c_2998, 0xba3c_2990, "a198293cba89442404ff2590293cba"),
    ];
    for (arg, proc_, expected) in rows {
        assert_eq!(hex(&encode_i386(arg, proc_)), expected);
    }
}

#[test]
fn oracle_aarch64_rows() {
    let rows: [(u64, u64, u64, &str); 6] = [
        (
            0x5a1f_b000,
            0x5a1f_c018,
            0x5a1f_c010,
            "c08000587080005800021fd600000000",
        ),
        (
            0x5a1f_b010,
            0x5a1f_c030,
            0x5a1f_c028,
            "00810058b080005800021fd600000000",
        ),
        (
            0x5a1f_b020,
            0x5a1f_c048,
            0x5a1f_c040,
            "40810058f080005800021fd600000000",
        ),
        (
            0x5a1f_b030,
            0x5a1f_c060,
            0x5a1f_c058,
            "808100583081005800021fd600000000",
        ),
        (
            0x5a1f_b640,
            0x5a1f_c978,
            0x5a1f_c970,
            "c09900587099005800021fd600000000",
        ),
        (
            0x5a1f_bff0,
            0x5a1f_d800,
            0x5a1f_d7f8,
            "80c0005830c0005800021fd600000000",
        ),
    ];
    for (thunk, arg, proc_, expected) in rows {
        assert_eq!(hex(&encode_aarch64(thunk, arg, proc_)), expected);
    }
}
