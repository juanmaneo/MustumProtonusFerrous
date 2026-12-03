use mpf_wtsapi32::session::{
    enumerate_sessions_w_buffer, session_info_w_buffer, SessionBufferError, SessionInfo,
    WTSINFOW_SIZE, WTS_SESSION_INFOW_SIZE,
};

const WIN_STATION_NAME: usize = 32;
const DOMAIN: usize = 96;
const USER_NAME: usize = 130;
const CURRENT_TIME: usize = 208;

fn units_at(buf: &[u8], at: usize, count: usize) -> Vec<u16> {
    let (pairs, _) = buf[at..at + count * 2].as_chunks::<2>();
    pairs.iter().map(|pair| u16::from_le_bytes(*pair)).collect()
}

fn utf16(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn info<'a>(domain: &'a str, user_name: &'a str) -> SessionInfo<'a> {
    SessionInfo {
        session_id: 3,
        domain,
        user_name,
        current_time: 0x01DA_0000_1234_5678,
    }
}

#[test]
fn wtsinfow_layout_matches_wine_win64() {
    assert_eq!(
        WTSINFOW_SIZE, 216,
        "sizeof(WTSINFOW) measured under Wine 11.22"
    );
    assert_eq!(
        WTS_SESSION_INFOW_SIZE, 24,
        "sizeof(WTS_SESSION_INFOW) on win64"
    );
}

#[test]
fn session_info_fills_the_fields_wine_fills() {
    let buf = session_info_w_buffer(&info("HOST", "neo"));
    assert_eq!(buf.len(), WTSINFOW_SIZE, "the result is one whole WTSINFOW");
    assert_eq!(&buf[0..4], &0u32.to_le_bytes(), "State is WTSActive");
    assert_eq!(&buf[4..8], &3u32.to_le_bytes(), "SessionId is the caller's");
    assert!(
        buf[8..WIN_STATION_NAME].iter().all(|b| *b == 0),
        "byte counters stay zero"
    );
    assert_eq!(
        units_at(&buf, WIN_STATION_NAME, 8),
        utf16("Console\0"),
        "WinStationName is Console"
    );
    assert_eq!(
        units_at(&buf, DOMAIN, 5),
        utf16("HOST\0"),
        "Domain is the computer name"
    );
    assert_eq!(
        units_at(&buf, USER_NAME, 4),
        utf16("neo\0"),
        "UserName is the user name"
    );
    assert_eq!(
        &buf[CURRENT_TIME..CURRENT_TIME + 8],
        &0x01DA_0000_1234_5678u64.to_le_bytes(),
        "CurrentTime is the system file time"
    );
    assert!(
        buf[176..CURRENT_TIME].iter().all(|b| *b == 0),
        "the other timestamps stay zero"
    );
}

#[test]
fn session_info_accepts_names_that_exactly_fit() {
    let domain = "D".repeat(16);
    let user = "U".repeat(20);
    let buf = session_info_w_buffer(&info(&domain, &user));
    assert_eq!(
        units_at(&buf, DOMAIN, 17),
        utf16(&format!("{domain}\0")),
        "domain keeps all 16 units"
    );
    assert_eq!(
        units_at(&buf, USER_NAME, 21),
        utf16(&format!("{user}\0")),
        "user keeps all 20 units"
    );
}

#[test]
fn session_info_leaves_domain_empty_when_it_does_not_fit() {
    let buf = session_info_w_buffer(&info(&"D".repeat(17), "u"));
    assert_eq!(
        units_at(&buf, DOMAIN, 17),
        vec![0; 17],
        "Wine zero-initializes the domain field and ignores GetComputerNameW failure"
    );
}

#[test]
fn session_info_leaves_user_name_empty_when_it_does_not_fit() {
    let buf = session_info_w_buffer(&info("d", &"U".repeat(21)));
    assert_eq!(
        units_at(&buf, USER_NAME, 21),
        vec![0; 21],
        "Wine zero-initializes the user field and ignores GetUserNameW failure"
    );
}

#[test]
fn session_info_counts_utf16_units_not_chars() {
    let astral = "\u{1F600}".repeat(9);
    let buf = session_info_w_buffer(&info(&astral, "u"));
    assert_eq!(
        units_at(&buf, DOMAIN, 17),
        vec![0; 17],
        "each astral character occupies two UTF-16 units"
    );
}

#[test]
fn session_info_accepts_astral_names_that_exactly_fit() {
    let astral = "\u{1F600}".repeat(8);
    let buf = session_info_w_buffer(&info(&astral, "u"));
    assert_eq!(
        units_at(&buf, DOMAIN, 17),
        utf16(&format!("{astral}\0")),
        "8 astral characters are 16 units and fit with the terminator"
    );
}

#[test]
fn overflow_error_message_names_the_base_address() {
    let err = enumerate_sessions_w_buffer(7, u64::MAX - 23).expect_err("base overflows");
    assert_eq!(
        err.to_string(),
        format!(
            "buffer at {:#x} is too close to the address space end for its name pointer",
            u64::MAX - 23
        ),
        "the message quotes the base address in hex"
    );
}

#[test]
fn enumerate_sessions_rejects_a_base_whose_name_pointer_overflows() {
    assert_eq!(
        enumerate_sessions_w_buffer(7, u64::MAX - 23),
        Err(SessionBufferError::AddressOverflow {
            base: u64::MAX - 23
        }),
        "base plus 24 does not fit in 64 bits"
    );
    assert!(
        enumerate_sessions_w_buffer(7, u64::MAX - 24).is_ok(),
        "base plus 24 that exactly fits is accepted"
    );
}

#[test]
fn enumerate_sessions_is_one_console_session() {
    let buf = enumerate_sessions_w_buffer(7, 0x1000).expect("a low address has room");
    assert_eq!(buf.len(), 40, "the struct plus the 16-byte Console name");
    assert_eq!(&buf[0..4], &7u32.to_le_bytes(), "SessionId is the caller's");
    assert_eq!(
        &buf[8..16],
        &(0x1000u64 + 24).to_le_bytes(),
        "pWinStationName points just past the struct"
    );
    assert_eq!(&buf[16..20], &0u32.to_le_bytes(), "State is WTSActive");
    assert_eq!(
        units_at(&buf, 24, 8),
        utf16("Console\0"),
        "the name is Console and terminated"
    );
}
