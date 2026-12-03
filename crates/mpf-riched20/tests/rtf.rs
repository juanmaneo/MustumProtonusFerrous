use mpf_riched20::rtf::*;

#[test]
fn exports_rtf_token_classes_and_sentinels() {
    assert_eq!(rtfTpi, 1440);
    assert_eq!(rtfBufSiz, 1024);
    assert_eq!(rtfNoParam, -1_000_000);
    assert_eq!(rtfNoStyleNum, 222);
    assert_eq!(rtfNormalStyleNum, 0);
    assert_eq!(
        (
            rtfUnknown,
            rtfGroup,
            rtfText,
            rtfControl,
            rtfEOF,
            rtfMaxClass
        ),
        (0, 1, 2, 3, 4, 5)
    );
    assert_eq!((rtfBeginGroup, rtfEndGroup), (0, 1));
}

#[test]
fn exports_control_and_character_attribute_identifiers() {
    assert_eq!((rtfVersion, rtfDefFont, rtfCharSet), (0, 1, 2));
    assert_eq!((rtfDestination, rtfFontTbl, rtfFontAltName), (3, 0, 1));
    assert_eq!((rtfCharAttr, rtfPlain, rtfBold, rtfItalic), (12, 0, 1, 12));
    assert_eq!((rtfUnderline, rtfNoUnderline, rtfFontSize), (20, 23, 11));
    assert_eq!(
        (rtfSpecialChar, rtfPar, rtfTab, rtfUnicode),
        (6, 28, 37, 58)
    );
}

#[test]
fn exports_language_and_style_identifiers() {
    assert_eq!(
        (
            rtfLangNoLang,
            rtfLangUSEnglish,
            rtfLangUKEnglish,
            rtfLangJapanese,
            rtfLangSimplifiedChinese,
            rtfLangTraditionalChinese,
            rtfLangUrdu,
        ),
        (0x0400, 0x0409, 0x0809, 0x0411, 0x0804, 0x0404, 0x0420)
    );
    assert_eq!((rtfParStyle, rtfCharStyle, rtfSectStyle), (0, 1, 2));
}
