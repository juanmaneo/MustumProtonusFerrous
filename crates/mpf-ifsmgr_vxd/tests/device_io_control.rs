//! Public-API checks for the `struct win32apireq` memory image that
//! `IFSMGR_DeviceIoControl` reads from `lpvInBuffer` and writes to
//! `lpvOutBuffer` in `dlls/ifsmgr.vxd/ifsmgr.c`.

use core::mem::{align_of, offset_of, size_of};
use mpf_ifsmgr_vxd::{
    device_io_control, device_io_control_into, Win32ApiRequest, IFS_IOCTL_21, IFS_IOCTL_2F,
    IFS_IOCTL_GET_RES,
};

const REQUEST_IMAGE: [u8; 36] = [
    0x01, 0x02, 0x03, 0x04, // proid
    0x05, 0x06, 0x07, 0x08, // eax
    0x09, 0x0a, 0x0b, 0x0c, // ebx
    0x0d, 0x0e, 0x0f, 0x10, // ecx
    0x11, 0x12, 0x13, 0x14, // edx
    0x15, 0x16, 0x17, 0x18, // esi
    0x19, 0x1a, 0x1b, 0x1c, // edi
    0x1d, 0x1e, 0x1f, 0x20, // ebp
    0x21, 0x22, // error
    0x23, 0x24, // pad
];

fn sample_request() -> Win32ApiRequest {
    Win32ApiRequest {
        proid: 0x0403_0201,
        eax: 0x0807_0605,
        ebx: 0x0c0b_0a09,
        ecx: 0x100f_0e0d,
        edx: 0x1413_1211,
        esi: 0x1817_1615,
        edi: 0x1c1b_1a19,
        ebp: 0x201f_1e1d,
        error: 0x2221,
        pad: 0x2423,
    }
}

#[test]
fn request_fields_sit_at_the_c_struct_offsets() {
    // struct win32apireq: eight unsigned long fields, then two unsigned short fields.
    assert_eq!(size_of::<Win32ApiRequest>(), 36);
    assert_eq!(align_of::<Win32ApiRequest>(), 4);
    assert_eq!(offset_of!(Win32ApiRequest, proid), 0);
    assert_eq!(offset_of!(Win32ApiRequest, eax), 4);
    assert_eq!(offset_of!(Win32ApiRequest, ebx), 8);
    assert_eq!(offset_of!(Win32ApiRequest, ecx), 12);
    assert_eq!(offset_of!(Win32ApiRequest, edx), 16);
    assert_eq!(offset_of!(Win32ApiRequest, esi), 20);
    assert_eq!(offset_of!(Win32ApiRequest, edi), 24);
    assert_eq!(offset_of!(Win32ApiRequest, ebp), 28);
    assert_eq!(offset_of!(Win32ApiRequest, error), 32);
    assert_eq!(offset_of!(Win32ApiRequest, pad), 34);
}

#[test]
fn request_image_is_little_endian_in_c_field_order() {
    assert_eq!(sample_request().to_le_bytes(), REQUEST_IMAGE);
}

#[test]
fn request_image_decodes_to_the_c_fields() {
    assert_eq!(
        Win32ApiRequest::from_le_bytes(&REQUEST_IMAGE),
        sample_request()
    );
}

#[test]
fn request_image_round_trips_every_field() {
    let request = Win32ApiRequest {
        proid: u32::MAX,
        eax: 0x8000_0001,
        ebx: 0,
        ecx: 0xffff_fffe,
        edx: 0x1234_5678,
        esi: 0x8765_4321,
        edi: 0xaaaa_5555,
        ebp: 0x5555_aaaa,
        error: u16::MAX,
        pad: 0x8001,
    };

    assert_eq!(
        Win32ApiRequest::from_le_bytes(&request.to_le_bytes()),
        request
    );
}

#[test]
fn control_on_a_request_image_zeroes_metadata_in_the_output_image() {
    // ifsmgr.c copies only eax..ebp into the context and writes the output with
    // memset zero, so proid, error, and pad read back as zero in the output image.
    let input = Win32ApiRequest {
        proid: 0xdead_beef,
        eax: 0x1234_5678,
        ebx: 0x9abc_def0,
        error: 0x5555,
        pad: 0xaaaa,
        ..Win32ApiRequest::default()
    };
    let decoded = Win32ApiRequest::from_le_bytes(&input.to_le_bytes());

    let output = device_io_control(IFS_IOCTL_21, &decoded, |interrupt, context| {
        assert_eq!(interrupt, 0x21);
        context.eax = context.eax.wrapping_add(1);
    })
    .expect("IFS_IOCTL_21 returns TRUE");
    let image = output.to_le_bytes();

    assert_eq!(image[0..4], [0; 4]);
    assert_eq!(image[4..8], 0x1234_5679u32.to_le_bytes());
    assert_eq!(image[8..12], 0x9abc_def0u32.to_le_bytes());
    assert_eq!(image[32..36], [0; 4]);
}

#[test]
fn in_place_control_reads_the_request_before_writing_the_result() {
    // ifsmgr.c converts pIn to a CONTEXT before writing pOut, so one buffer can
    // serve as both input and output. Rust borrows forbid aliasing, so the caller
    // copies the input first and then writes the result over the same storage.
    let mut buffer = sample_request();
    let separate = device_io_control(IFS_IOCTL_2F, &buffer, |interrupt, context| {
        assert_eq!(interrupt, 0x2f);
        context.ecx = 0x3333_3333;
    });

    let input = buffer;
    let succeeded = device_io_control_into(IFS_IOCTL_2F, &input, &mut buffer, |_, context| {
        context.ecx = 0x3333_3333;
    });

    assert!(succeeded);
    assert_eq!(Some(buffer), separate);
    assert_eq!(buffer.ecx, 0x3333_3333);
    assert_eq!(buffer.proid, 0);
}

#[test]
fn unsupported_control_leaves_the_shared_buffer_untouched() {
    let mut buffer = sample_request();
    let before = buffer;
    let input = buffer;

    let succeeded = device_io_control_into(IFS_IOCTL_GET_RES, &input, &mut buffer, |_, _| {
        panic!("unsupported controls must not call the interrupt handler")
    });

    assert!(!succeeded);
    assert_eq!(buffer, before);
}
