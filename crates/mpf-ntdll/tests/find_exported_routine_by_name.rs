//! Public tests for Wine `RtlFindExportedRoutineByName` behavior.

use std::ffi::CStr;

use mpf_ntdll::image::rtl_find_exported_routine_by_name;

const DOS_SIGNATURE: u16 = 0x5A4D;
const NT_SIGNATURE: u32 = 0x0000_4550;
const NT_HEADER_OFFSET: usize = 0x80;
const NT_HEADER_PREFIX_SIZE: usize = 24;
const PE32_OPTIONAL_HEADER_SIZE: u16 = 0xE0;
const PE32_PLUS_OPTIONAL_HEADER_SIZE: u16 = 0xF0;
const IMAGE_EXPORT_DIRECTORY_RVA: u32 = 0x1000;
const IMAGE_EXPORT_DIRECTORY_SIZE: u32 = 0x100;
const IMAGE_EXPORT_DIRECTORY_OFFSET: usize = 0x1000;
const IMAGE_EXPORT_DIRECTORY_FIXED_SIZE: u32 = 40;
const FUNCTION_TABLE_OFFSET: usize = 0x1040;
const NAME_TABLE_OFFSET: usize = 0x1050;
const NAME_ORDINAL_TABLE_OFFSET: usize = 0x1060;
const ALPHA_NAME_OFFSET: usize = 0x1070;
const FORWARDED_NAME_OFFSET: usize = 0x1080;
const ZULU_NAME_OFFSET: usize = 0x1090;
const IMAGE_SIZE: usize = 0x1200;

#[derive(Clone, Copy)]
enum PeFormat {
    Pe32,
    Pe32Plus,
}

impl PeFormat {
    fn optional_header_size(self) -> u16 {
        match self {
            Self::Pe32 => PE32_OPTIONAL_HEADER_SIZE,
            Self::Pe32Plus => PE32_PLUS_OPTIONAL_HEADER_SIZE,
        }
    }

    fn optional_header_magic(self) -> u16 {
        match self {
            Self::Pe32 => 0x010B,
            Self::Pe32Plus => 0x020B,
        }
    }

    fn number_of_rva_and_sizes_offset(self) -> usize {
        match self {
            Self::Pe32 => 92,
            Self::Pe32Plus => 108,
        }
    }

    fn data_directory_offset(self) -> usize {
        match self {
            Self::Pe32 => 96,
            Self::Pe32Plus => 112,
        }
    }
}

fn write_u16(image_bytes: &mut [u8], offset: usize, value: u16) {
    image_bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn write_u32(image_bytes: &mut [u8], offset: usize, value: u32) {
    image_bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn c_string(value: &'static [u8]) -> &'static CStr {
    CStr::from_bytes_with_nul(value).expect("test export names are valid C strings")
}

fn image_with_exports(format: PeFormat) -> Vec<u8> {
    let mut image_bytes = vec![0; IMAGE_SIZE];
    let nt_header_offset_u32 =
        u32::try_from(NT_HEADER_OFFSET).expect("fixture NT-header offset fits in a PE field");
    write_u16(&mut image_bytes, 0, DOS_SIGNATURE);
    write_u32(&mut image_bytes, 0x3C, nt_header_offset_u32);
    write_u32(&mut image_bytes, NT_HEADER_OFFSET, NT_SIGNATURE);

    let file_header_offset = NT_HEADER_OFFSET + 4;
    write_u16(&mut image_bytes, file_header_offset + 2, 0);
    write_u16(
        &mut image_bytes,
        file_header_offset + 16,
        format.optional_header_size(),
    );

    let optional_header_base = NT_HEADER_OFFSET + NT_HEADER_PREFIX_SIZE;
    write_u16(
        &mut image_bytes,
        optional_header_base,
        format.optional_header_magic(),
    );
    write_u32(
        &mut image_bytes,
        optional_header_base + format.number_of_rva_and_sizes_offset(),
        16,
    );
    let export_data_directory_offset = optional_header_base + format.data_directory_offset();
    write_u32(
        &mut image_bytes,
        export_data_directory_offset,
        IMAGE_EXPORT_DIRECTORY_RVA,
    );
    write_u32(
        &mut image_bytes,
        export_data_directory_offset + 4,
        IMAGE_EXPORT_DIRECTORY_SIZE,
    );

    let function_table_rva =
        u32::try_from(FUNCTION_TABLE_OFFSET).expect("fixture function table RVA fits in PE field");
    let name_table_rva =
        u32::try_from(NAME_TABLE_OFFSET).expect("fixture name table RVA fits in PE field");
    let name_ordinal_table_rva = u32::try_from(NAME_ORDINAL_TABLE_OFFSET)
        .expect("fixture ordinal table RVA fits in PE field");
    let alpha_name_rva =
        u32::try_from(ALPHA_NAME_OFFSET).expect("fixture Alpha name RVA fits in PE field");
    let forwarded_name_rva =
        u32::try_from(FORWARDED_NAME_OFFSET).expect("fixture forwarded name RVA fits in PE field");
    let zulu_name_rva =
        u32::try_from(ZULU_NAME_OFFSET).expect("fixture Zulu name RVA fits in PE field");
    let export_directory_offset = usize::try_from(IMAGE_EXPORT_DIRECTORY_RVA)
        .expect("fixture export directory RVA fits in usize");
    write_u32(&mut image_bytes, export_directory_offset + 20, 3);
    write_u32(&mut image_bytes, export_directory_offset + 24, 3);
    write_u32(
        &mut image_bytes,
        export_directory_offset + 28,
        function_table_rva,
    );
    write_u32(
        &mut image_bytes,
        export_directory_offset + 32,
        name_table_rva,
    );
    write_u32(
        &mut image_bytes,
        export_directory_offset + 36,
        name_ordinal_table_rva,
    );

    write_u32(&mut image_bytes, FUNCTION_TABLE_OFFSET, 0x3000);
    write_u32(&mut image_bytes, FUNCTION_TABLE_OFFSET + 4, 0x1080);
    write_u32(&mut image_bytes, FUNCTION_TABLE_OFFSET + 8, 0x4000);
    write_u32(&mut image_bytes, NAME_TABLE_OFFSET, alpha_name_rva);
    write_u32(&mut image_bytes, NAME_TABLE_OFFSET + 4, forwarded_name_rva);
    write_u32(&mut image_bytes, NAME_TABLE_OFFSET + 8, zulu_name_rva);
    write_u16(&mut image_bytes, NAME_ORDINAL_TABLE_OFFSET, 0);
    write_u16(&mut image_bytes, NAME_ORDINAL_TABLE_OFFSET + 2, 1);
    write_u16(&mut image_bytes, NAME_ORDINAL_TABLE_OFFSET + 4, 2);

    image_bytes[ALPHA_NAME_OFFSET..ALPHA_NAME_OFFSET + b"Alpha\0".len()]
        .copy_from_slice(b"Alpha\0");
    image_bytes[FORWARDED_NAME_OFFSET..FORWARDED_NAME_OFFSET + b"CtrlRoutine\0".len()]
        .copy_from_slice(b"CtrlRoutine\0");
    image_bytes[ZULU_NAME_OFFSET..ZULU_NAME_OFFSET + b"Zulu\0".len()].copy_from_slice(b"Zulu\0");
    image_bytes
}

fn export_data_directory_offset(format: PeFormat) -> usize {
    NT_HEADER_OFFSET + NT_HEADER_PREFIX_SIZE + format.data_directory_offset()
}

#[test]
fn finds_named_exports_for_pe32_and_pe32_plus_without_bounds_checking_the_final_rva() {
    for format in [PeFormat::Pe32, PeFormat::Pe32Plus] {
        let image_bytes = image_with_exports(format);

        assert_eq!(
            rtl_find_exported_routine_by_name(Some(&image_bytes), c_string(b"Alpha\0")),
            Some(0x3000),
            "a direct export should return its image-relative function RVA",
        );
    }
}

#[test]
fn export_name_matching_is_case_sensitive_and_missing_names_return_none() {
    let image_bytes = image_with_exports(PeFormat::Pe32);

    assert_eq!(
        rtl_find_exported_routine_by_name(Some(&image_bytes), c_string(b"alpha\0")),
        None,
        "export lookup should preserve Wine's case-sensitive name matching",
    );
    assert_eq!(
        rtl_find_exported_routine_by_name(Some(&image_bytes), c_string(b"Missing\0")),
        None,
        "a name absent from the export table should not resolve",
    );
    assert_eq!(
        rtl_find_exported_routine_by_name(Some(&image_bytes), c_string(b"Aardvark\0")),
        None,
        "a name sorting before the first entry should not resolve",
    );
}

#[test]
fn forwarded_zero_and_out_of_range_ordinal_exports_return_none() {
    let image_bytes = image_with_exports(PeFormat::Pe32);
    assert_eq!(
        rtl_find_exported_routine_by_name(Some(&image_bytes), c_string(b"CtrlRoutine\0")),
        None,
        "a function RVA inside the export-directory range is a forwarder",
    );

    let mut zero_function_image = image_with_exports(PeFormat::Pe32);
    write_u32(&mut zero_function_image, FUNCTION_TABLE_OFFSET, 0);
    assert_eq!(
        rtl_find_exported_routine_by_name(Some(&zero_function_image), c_string(b"Alpha\0")),
        None,
        "a zero function RVA should not resolve",
    );

    let mut invalid_ordinal_image = image_with_exports(PeFormat::Pe32);
    write_u16(&mut invalid_ordinal_image, NAME_ORDINAL_TABLE_OFFSET, 3);
    assert_eq!(
        rtl_find_exported_routine_by_name(Some(&invalid_ordinal_image), c_string(b"Alpha\0")),
        None,
        "an ordinal outside NumberOfFunctions should not resolve",
    );
}

#[test]
fn missing_or_short_export_directories_return_none() {
    let mut missing_directory_image = image_with_exports(PeFormat::Pe32);
    write_u32(
        &mut missing_directory_image,
        export_data_directory_offset(PeFormat::Pe32),
        0,
    );
    assert_eq!(
        rtl_find_exported_routine_by_name(Some(&missing_directory_image), c_string(b"Alpha\0"),),
        None,
        "an absent export directory should not resolve a name",
    );

    let mut short_directory_image = image_with_exports(PeFormat::Pe32);
    write_u32(
        &mut short_directory_image,
        export_data_directory_offset(PeFormat::Pe32) + 4,
        IMAGE_EXPORT_DIRECTORY_FIXED_SIZE - 1,
    );
    assert_eq!(
        rtl_find_exported_routine_by_name(Some(&short_directory_image), c_string(b"Alpha\0")),
        None,
        "an export directory smaller than IMAGE_EXPORT_DIRECTORY should be rejected",
    );
}

#[test]
fn truncated_export_data_and_unterminated_names_return_none() {
    let mut truncated_directory_image = image_with_exports(PeFormat::Pe32);
    truncated_directory_image.truncate(IMAGE_EXPORT_DIRECTORY_OFFSET + 36);
    assert_eq!(
        rtl_find_exported_routine_by_name(Some(&truncated_directory_image), c_string(b"Alpha\0"),),
        None,
        "truncated IMAGE_EXPORT_DIRECTORY fields should not be read",
    );

    let mut unterminated_name_image = image_with_exports(PeFormat::Pe32);
    let unterminated_name_rva =
        u32::try_from(IMAGE_SIZE - 1).expect("fixture name RVA fits in PE field");
    write_u32(
        &mut unterminated_name_image,
        NAME_TABLE_OFFSET,
        unterminated_name_rva,
    );
    unterminated_name_image[IMAGE_SIZE - 1] = b'X';
    assert_eq!(
        rtl_find_exported_routine_by_name(Some(&unterminated_name_image), c_string(b"Alpha\0"),),
        None,
        "an export name without a bounded NUL terminator should be rejected",
    );

    let mut out_of_bounds_name_image = image_with_exports(PeFormat::Pe32);
    write_u32(&mut out_of_bounds_name_image, NAME_TABLE_OFFSET, u32::MAX);
    assert_eq!(
        rtl_find_exported_routine_by_name(Some(&out_of_bounds_name_image), c_string(b"Alpha\0"),),
        None,
        "an out-of-bounds export-name RVA should be rejected",
    );
}

#[test]
fn truncated_name_ordinal_and_function_tables_return_none() {
    let mut missing_name_table_image = image_with_exports(PeFormat::Pe32);
    write_u32(
        &mut missing_name_table_image,
        IMAGE_EXPORT_DIRECTORY_OFFSET + 32,
        u32::MAX,
    );
    assert_eq!(
        rtl_find_exported_routine_by_name(Some(&missing_name_table_image), c_string(b"Alpha\0"),),
        None,
        "an out-of-bounds name table should not resolve",
    );

    let mut missing_ordinal_table_image = image_with_exports(PeFormat::Pe32);
    write_u32(
        &mut missing_ordinal_table_image,
        IMAGE_EXPORT_DIRECTORY_OFFSET + 36,
        u32::MAX,
    );
    assert_eq!(
        rtl_find_exported_routine_by_name(Some(&missing_ordinal_table_image), c_string(b"Alpha\0"),),
        None,
        "an out-of-bounds name-ordinal table should not resolve",
    );

    let mut missing_function_table_image = image_with_exports(PeFormat::Pe32);
    write_u32(
        &mut missing_function_table_image,
        IMAGE_EXPORT_DIRECTORY_OFFSET + 28,
        u32::MAX,
    );
    assert_eq!(
        rtl_find_exported_routine_by_name(
            Some(&missing_function_table_image),
            c_string(b"Alpha\0"),
        ),
        None,
        "an out-of-bounds function table should not resolve",
    );
}

#[test]
fn absent_images_and_empty_name_tables_return_none() {
    assert_eq!(
        rtl_find_exported_routine_by_name(None, c_string(b"Alpha\0")),
        None,
        "a missing module image should not resolve a name",
    );

    let mut empty_name_table_image = image_with_exports(PeFormat::Pe32);
    write_u32(
        &mut empty_name_table_image,
        IMAGE_EXPORT_DIRECTORY_OFFSET + 24,
        0,
    );
    assert_eq!(
        rtl_find_exported_routine_by_name(Some(&empty_name_table_image), c_string(b"Alpha\0"),),
        None,
        "an empty export-name table should not resolve a name",
    );
}
