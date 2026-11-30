//! Source-grounded subset of Wine's `dlls/mmdevldr.vxd/mmdevldr.c`.
//!
//! Ported:
//! - `MMDEVLDR_DeviceIoControl` control code `5`: writes a zero `DWORD` into the output buffer
//!   and reports `sizeof(DWORD)` (4) as the number of bytes returned.
//! - Any other control code: reports failure (`FALSE`) and leaves the output buffer untouched.
//!
//! Skipped:
//! - The `FIXME` trace line: it is diagnostic logging with no observable effect on results.
//! - The `lpvInBuffer`, `cbInBuffer`, and `lpOverlapped` parameters: the C code never reads them.
//! - The `stdcall` export mapping in `mmdevldr.vxd.spec` and the Win16/VxD calling convention.
//! - Pointer/size validation of the C code: the C writes `*(DWORD*)lpvOutBuffer` without checking
//!   the buffer, so there is no defined behavior to copy. This port returns
//!   [`IoControlError::OutputTooSmall`] instead of writing out of bounds.

/// Control code handled by `MMDEVLDR_DeviceIoControl` (the only case in its `switch`).
pub const IOCTL_QUERY: u32 = 5;
/// `sizeof(DWORD)`: bytes written for [`IOCTL_QUERY`] and reported as bytes returned.
pub const DWORD_SIZE: usize = 4;

/// Failure cases of [`device_io_control`], each corresponding to a non-success path in the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IoControlError {
    /// The C `default:` branch, which returns `FALSE`.
    UnsupportedCode(u32),
    /// The output buffer cannot hold the `DWORD` that the C code writes unconditionally.
    OutputTooSmall { required: usize, actual: usize },
}

/// Model `MMDEVLDR_DeviceIoControl`.
///
/// On success returns the value stored in `*lpcbBytesReturned`.
pub fn device_io_control(code: u32, out_buffer: &mut [u8]) -> Result<u32, IoControlError> {
    match code {
        IOCTL_QUERY => {
            let actual = out_buffer.len();
            let out = out_buffer
                .get_mut(..DWORD_SIZE)
                .ok_or(IoControlError::OutputTooSmall {
                    required: DWORD_SIZE,
                    actual,
                })?;
            out.copy_from_slice(&[0; DWORD_SIZE]);
            Ok(DWORD_SIZE as u32)
        }
        _ => Err(IoControlError::UnsupportedCode(code)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_the_source() {
        assert_eq!(IOCTL_QUERY, 5);
        assert_eq!(DWORD_SIZE, 4);
    }

    #[test]
    fn query_writes_a_zero_dword_and_reports_four_bytes() {
        let mut out = [0xff; DWORD_SIZE];

        assert_eq!(device_io_control(IOCTL_QUERY, &mut out), Ok(4));
        assert_eq!(out, [0; DWORD_SIZE]);
    }

    #[test]
    fn query_leaves_bytes_past_the_dword_untouched() {
        let mut out = [0xaa; 8];

        assert_eq!(device_io_control(IOCTL_QUERY, &mut out), Ok(4));
        assert_eq!(out, [0, 0, 0, 0, 0xaa, 0xaa, 0xaa, 0xaa]);
    }

    #[test]
    fn query_rejects_an_empty_output_buffer() {
        let mut out: [u8; 0] = [];

        assert_eq!(
            device_io_control(IOCTL_QUERY, &mut out),
            Err(IoControlError::OutputTooSmall {
                required: 4,
                actual: 0,
            })
        );
    }

    #[test]
    fn query_rejects_a_buffer_one_byte_short_without_writing() {
        let mut out = [0x77; 3];

        assert_eq!(
            device_io_control(IOCTL_QUERY, &mut out),
            Err(IoControlError::OutputTooSmall {
                required: 4,
                actual: 3,
            })
        );
        assert_eq!(out, [0x77; 3]);
    }

    #[test]
    fn unsupported_codes_fail_and_leave_the_buffer_untouched() {
        for code in [0, 1, 4, 6, u32::MAX] {
            let mut out = [0x55; 4];

            assert_eq!(
                device_io_control(code, &mut out),
                Err(IoControlError::UnsupportedCode(code))
            );
            assert_eq!(out, [0x55; 4]);
        }
    }

    #[test]
    fn unsupported_code_is_reported_even_with_an_empty_buffer() {
        let mut out: [u8; 0] = [];

        assert_eq!(
            device_io_control(0, &mut out),
            Err(IoControlError::UnsupportedCode(0))
        );
    }
}
