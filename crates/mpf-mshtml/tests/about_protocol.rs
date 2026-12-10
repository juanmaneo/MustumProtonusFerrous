//! Public-API checks of Wine 11.22's `AboutProtocol_Start` document bytes.
//! Upstream baseline: `do_test_about_protocol` in
//! https://raw.githubusercontent.com/wine-mirror/wine/wine-11.22/dlls/mshtml/tests/protocol.c

use mpf_mshtml::{write_about_document, AboutDocumentError, AboutProtocol, ABOUT_MIME_TYPE};

const BLANK_DOCUMENT: &[u8] = b"\xff\xfe<\0H\0T\0M\0L\0>\0<\0/\0H\0T\0M\0L\0>\0\0\0";
const TEST_DOCUMENT: &[u8] = b"\xff\xfe<\0H\0T\0M\0L\0>\0t\0e\0s\0t\0<\0/\0H\0T\0M\0L\0>\0\0\0";
const E_NOTIMPL: i32 = 0x8000_4001u32 as i32;

fn utf16le(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn assert_document(url: &[u16], expected: &[u8]) {
    let mut exact_output = vec![0xa5; expected.len()];
    let exact_written = write_about_document(url, &mut exact_output)
        .expect("an exactly sized buffer should hold the whole document");
    assert_eq!(
        exact_written,
        expected.len(),
        "the byte count should include the BOM and UTF-16 NUL"
    );
    assert_eq!(
        exact_output, expected,
        "the complete document should match the expected UTF-16LE bytes"
    );

    let mut oversized_output = vec![0xa5; expected.len() + 3];
    let oversized_written = write_about_document(url, &mut oversized_output)
        .expect("an oversized buffer should hold the whole document");
    assert_eq!(
        oversized_written,
        expected.len(),
        "extra capacity should not increase the reported document size"
    );
    assert_eq!(
        &oversized_output[..oversized_written],
        expected,
        "extra capacity should not change the document bytes"
    );
    assert_eq!(
        &oversized_output[oversized_written..],
        &[0xa5; 3],
        "bytes after the document should remain untouched"
    );
}

#[test]
fn wine_about_blank_bytes_include_bom_and_terminator() {
    let url: Vec<u16> = "about:blank".encode_utf16().collect();
    assert_document(&url, BLANK_DOCUMENT);
    assert_eq!(
        BLANK_DOCUMENT.len(),
        30,
        "Wine's blank document is 30 bytes"
    );
}

#[test]
fn wine_about_test_bytes_include_verbatim_payload() {
    let url: Vec<u16> = "about:test".encode_utf16().collect();
    assert_document(&url, TEST_DOCUMENT);
    assert_eq!(TEST_DOCUMENT.len(), 38, "Wine's test document is 38 bytes");
}

#[test]
fn wine_other_scheme_generates_the_blank_document() {
    let url: Vec<u16> = "res:blank".encode_utf16().collect();
    assert_document(&url, BLANK_DOCUMENT);
}

#[test]
fn every_about_document_uses_the_html_mime_type() {
    assert_eq!(
        ABOUT_MIME_TYPE, "text/html",
        "the MIME type should match Wine's ReportProgress value"
    );
}

#[test]
fn empty_short_and_case_mismatched_schemes_generate_blank_documents() {
    for input in [
        "",
        "a",
        "about",
        "about:",
        "About:test",
        "ABOUT:test",
        " about:test",
        "xabout:test",
        "aboutx:test",
        "https://example.test/",
        "blank",
    ] {
        let url: Vec<u16> = input.encode_utf16().collect();
        assert_document(&url, BLANK_DOCUMENT);
    }
}

#[test]
fn only_exact_lowercase_blank_is_special() {
    for (input, expected_html) in [
        ("about:Blank", "\u{feff}<HTML>Blank</HTML>\0"),
        ("about:BLANK", "\u{feff}<HTML>BLANK</HTML>\0"),
        ("about:blank ", "\u{feff}<HTML>blank </HTML>\0"),
        ("about: blank", "\u{feff}<HTML> blank</HTML>\0"),
        ("about:blank?x#y", "\u{feff}<HTML>blank?x#y</HTML>\0"),
        ("about:blank/", "\u{feff}<HTML>blank/</HTML>\0"),
        ("about:about:blank", "\u{feff}<HTML>about:blank</HTML>\0"),
    ] {
        let url: Vec<u16> = input.encode_utf16().collect();
        let expected = utf16le(expected_html);
        assert_document(&url, &expected);
    }
}

#[test]
fn markup_escapes_queries_fragments_and_whitespace_are_not_transformed() {
    let url: Vec<u16> = "about:<b>&\"'%20?query#fragment\r\n\t"
        .encode_utf16()
        .collect();
    let expected = utf16le("\u{feff}<HTML><b>&\"'%20?query#fragment\r\n\t</HTML>\0");
    assert_document(&url, &expected);
}

#[test]
fn non_ascii_and_supplementary_characters_have_exact_little_endian_bytes() {
    let url: Vec<u16> = "about:\u{e9}\u{6c34}\u{1f600}".encode_utf16().collect();
    let expected =
        b"\xff\xfe<\0H\0T\0M\0L\0>\0\xe9\x00\x34\x6c\x3d\xd8\x00\xde<\0/\0H\0T\0M\0L\0>\0\0\0";
    assert_document(&url, expected);
}

#[test]
fn unpaired_surrogates_are_preserved_without_unicode_repair() {
    let url = [0x61, 0x62, 0x6f, 0x75, 0x74, 0x3a, 0xd800, 0x41, 0xdc00];
    let expected = b"\xff\xfe<\0H\0T\0M\0L\0>\0\x00\xd8\x41\x00\x00\xdc<\0/\0H\0T\0M\0L\0>\0\0\0";
    assert_document(&url, expected);
}

#[test]
fn first_nul_ends_the_native_style_url() {
    for (input, expected) in [
        ("about:test\0", TEST_DOCUMENT),
        ("about:test\0ignored", TEST_DOCUMENT),
        ("about:blank\0not-blank", BLANK_DOCUMENT),
        ("about:\0test", BLANK_DOCUMENT),
        ("abo\0ut:test", BLANK_DOCUMENT),
        ("\0about:test", BLANK_DOCUMENT),
    ] {
        let url: Vec<u16> = input.encode_utf16().collect();
        assert_document(&url, expected);
    }
}

#[test]
fn every_undersized_buffer_is_unchanged_and_reports_the_complete_size() {
    for (input, expected_size) in [("about:blank", 30), ("about:test", 38)] {
        let url: Vec<u16> = input.encode_utf16().collect();
        for capacity in 0..expected_size {
            let mut output = vec![0xa5; capacity];
            assert_eq!(
                write_about_document(&url, &mut output),
                Err(AboutDocumentError::BufferTooSmall {
                    required: expected_size,
                    available: capacity,
                }),
                "capacity {capacity} should report the complete {expected_size}-byte requirement"
            );
            assert_eq!(
                output,
                vec![0xa5; capacity],
                "a short buffer must not receive even a partial BOM or document"
            );
        }
    }
}

#[test]
fn required_size_can_be_used_to_allocate_and_retry() {
    let url: Vec<u16> = "about:test".encode_utf16().collect();
    let failure = write_about_document(&url, &mut [])
        .expect_err("an empty output should report the required document size");
    let required_size = match failure {
        AboutDocumentError::BufferTooSmall {
            required,
            available,
        } => {
            assert_eq!(
                available, 0,
                "the error should retain the supplied capacity"
            );
            required
        }
        unexpected => panic!("unexpected document generation error: {unexpected}"),
    };
    let mut output = vec![0; required_size];
    let written = write_about_document(&url, &mut output)
        .expect("retrying with the reported size should succeed");
    assert_eq!(written, required_size, "retry should fill the sized buffer");
    assert_eq!(
        output, TEST_DOCUMENT,
        "a retry should produce the same complete Wine document"
    );
    assert_eq!(
        failure.to_string(),
        "about: document requires 38 output bytes, but only 0 are available",
        "the error should describe both the requirement and supplied capacity"
    );
    assert!(
        std::error::Error::source(&failure).is_none(),
        "a buffer sizing error should have no underlying OS or COM error"
    );
}

#[test]
fn large_payload_is_bounded_by_caller_storage_without_a_new_url_length_limit() {
    let payload = "x".repeat(65_536);
    let url: Vec<u16> = format!("about:{payload}").encode_utf16().collect();
    let expected = utf16le(&format!("\u{feff}<HTML>{payload}</HTML>\0"));
    assert_document(&url, &expected);
}

#[test]
fn protocol_reads_owned_document_in_partial_byte_chunks_and_reports_eof() {
    let url: Vec<u16> = "about:test".encode_utf16().collect();
    let mut protocol = AboutProtocol::new(&url).expect("protocol construction should succeed");
    let mut actual = Vec::new();
    loop {
        let mut buffer = [0xa5; 7];
        let mut bytes_read = usize::MAX;
        let status = protocol.read(&mut buffer, &mut bytes_read);
        if status == 1 {
            assert_eq!(bytes_read, 0, "EOF should report zero bytes");
            break;
        }
        assert_eq!(status, 0, "nonempty reads should return S_OK");
        assert!(bytes_read > 0, "S_OK should report copied bytes");
        actual.extend_from_slice(&buffer[..bytes_read]);
        assert_eq!(
            &buffer[bytes_read..],
            &[0xa5; 7][bytes_read..],
            "unused output bytes should remain unchanged"
        );
    }
    assert_eq!(
        actual, TEST_DOCUMENT,
        "reads should reconstruct the entire document"
    );
    let mut eof_buffer = [0xa5; 7];
    let mut bytes_read = usize::MAX;
    assert_eq!(
        protocol.read(&mut eof_buffer, &mut bytes_read),
        1,
        "repeated EOF should return S_FALSE"
    );
    assert_eq!(bytes_read, 0, "repeated EOF should report zero bytes");
}

#[test]
fn protocol_empty_read_does_not_advance_and_seek_is_unimplemented() {
    let url: Vec<u16> = "about:test".encode_utf16().collect();
    let mut protocol = AboutProtocol::new(&url).expect("protocol construction should succeed");
    let mut empty: [u8; 0] = [];
    let mut bytes_read = usize::MAX;
    assert_eq!(
        protocol.read(&mut empty, &mut bytes_read),
        1,
        "empty reads should return S_FALSE"
    );
    assert_eq!(bytes_read, 0, "empty reads should report zero bytes");

    let mut position = 0xdead_beef;
    assert_eq!(
        protocol.seek(-42, u32::MAX, Some(&mut position)),
        E_NOTIMPL,
        "seek should return E_NOTIMPL"
    );
    assert_eq!(
        position, 0xdead_beef,
        "unimplemented seek should leave position untouched"
    );
    assert_eq!(
        protocol.seek(0, 0, None),
        E_NOTIMPL,
        "seek should accept an absent output"
    );

    let mut first = [0; 2];
    assert_eq!(
        protocol.read(&mut first, &mut bytes_read),
        0,
        "the cursor should remain at the beginning"
    );
    assert_eq!(
        bytes_read, 2,
        "the first read should copy the requested bytes"
    );
    assert_eq!(
        &first,
        &TEST_DOCUMENT[..2],
        "the first bytes should include the BOM"
    );
}

#[test]
fn protocol_start_replaces_document_and_resets_cursor_after_termination() {
    let blank_url: Vec<u16> = "about:blank".encode_utf16().collect();
    let test_url: Vec<u16> = "about:test".encode_utf16().collect();
    let mut protocol = AboutProtocol::new(&test_url).expect("protocol construction should succeed");
    let mut first = [0; 3];
    let mut bytes_read = 0;
    assert_eq!(
        protocol.read(&mut first, &mut bytes_read),
        0,
        "initial read should succeed"
    );
    assert_eq!(bytes_read, 3, "initial read should copy three bytes");

    assert_eq!(
        protocol.terminate(u32::MAX),
        0,
        "terminate should return S_OK"
    );
    let mut after_terminate = [0; 2];
    assert_eq!(
        protocol.read(&mut after_terminate, &mut bytes_read),
        0,
        "terminate should preserve readable data"
    );
    assert_eq!(
        &after_terminate,
        &TEST_DOCUMENT[3..5],
        "terminate should not reset the cursor"
    );

    protocol
        .start(&blank_url)
        .expect("starting another document should succeed");
    let mut actual = vec![0; BLANK_DOCUMENT.len()];
    assert_eq!(
        protocol.read(&mut actual, &mut bytes_read),
        0,
        "read after restart should succeed"
    );
    assert_eq!(
        bytes_read,
        BLANK_DOCUMENT.len(),
        "restart should expose the new document length"
    );
    assert_eq!(
        actual, BLANK_DOCUMENT,
        "restart should replace document and reset cursor"
    );
    assert_eq!(
        protocol.terminate(0),
        0,
        "repeated termination should return S_OK"
    );
}
