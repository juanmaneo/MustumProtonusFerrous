//! Argument validation for Wine's semi-stub `BCryptGenRandom` implementation.

use crate::algorithm::AlgId;
use crate::Status;

/// `BCRYPT_USE_SYSTEM_PREFERRED_RNG`.
pub const USE_SYSTEM_PREFERRED_RNG: u32 = 0x0000_0002;

/// Runs the source selection and buffer checks of Wine's `BCryptGenRandom`.
///
/// `None` represents a null algorithm handle; `Some` represents an already
/// validated provider handle. `fill` supplies the platform RNG operation so
/// callers can use an OS cryptographic random source. Wine ignores unsupported
/// flag bits after logging them. A too-short Rust slice returns
/// `STATUS_INVALID_PARAMETER` to avoid writing beyond the supplied memory.
pub fn generate_random_with(
    algorithm: Option<AlgId>,
    buffer: Option<&mut [u8]>,
    count: u32,
    flags: u32,
    fill: fn(&mut [u8]) -> bool,
) -> Status {
    if algorithm.is_none() && flags & USE_SYSTEM_PREFERRED_RNG == 0 {
        return Status::InvalidHandle;
    }
    if algorithm.is_some_and(|algorithm| algorithm != AlgId::Rng) {
        return Status::InvalidHandle;
    }

    let Some(buffer) = buffer else {
        return Status::InvalidParameter;
    };
    let count = count as usize;
    if count > buffer.len() {
        return Status::InvalidParameter;
    }
    if count == 0 {
        return Status::Success;
    }

    if fill(&mut buffer[..count]) {
        Status::Success
    } else {
        Status::NotImplemented
    }
}

#[cfg(test)]
mod tests {
    use super::{generate_random_with, USE_SYSTEM_PREFERRED_RNG};
    use crate::{algorithm::AlgId, Status};

    fn fill_success(output: &mut [u8]) -> bool {
        output.fill(0xA5);
        true
    }

    fn fill_failure(_: &mut [u8]) -> bool {
        false
    }

    #[test]
    fn rejects_missing_or_non_rng_handles_before_using_the_buffer() {
        assert_eq!(
            generate_random_with(None, None, 0, 0, fill_success),
            Status::InvalidHandle
        );
        assert_eq!(
            generate_random_with(Some(AlgId::Aes), Some(&mut []), 0, 0, fill_success,),
            Status::InvalidHandle
        );
        assert_eq!(Status::InvalidHandle.code(), 0xC000_0008);
    }

    #[test]
    fn rejects_null_and_short_buffers_after_validating_the_rng_source() {
        assert_eq!(
            generate_random_with(None, None, 0, USE_SYSTEM_PREFERRED_RNG, fill_success,),
            Status::InvalidParameter
        );
        assert_eq!(
            generate_random_with(None, None, 1, USE_SYSTEM_PREFERRED_RNG, fill_success,),
            Status::InvalidParameter
        );
        assert_eq!(
            generate_random_with(Some(AlgId::Rng), None, 1, 0, fill_success),
            Status::InvalidParameter
        );
        assert_eq!(
            generate_random_with(Some(AlgId::Rng), Some(&mut [0; 1]), 2, 0, fill_success,),
            Status::InvalidParameter
        );
    }

    #[test]
    fn zero_length_requests_succeed_without_calling_the_provider() {
        let status = generate_random_with(
            None,
            Some(&mut []),
            0,
            USE_SYSTEM_PREFERRED_RNG | 0x1,
            fill_failure,
        );
        assert_eq!(status, Status::Success);
    }

    #[test]
    fn fills_only_the_requested_prefix_for_the_system_or_rng_provider() {
        for (algorithm, flags) in [(None, USE_SYSTEM_PREFERRED_RNG), (Some(AlgId::Rng), 0)] {
            let mut buffer = [0; 4];
            let status =
                generate_random_with(algorithm, Some(&mut buffer), 2, flags | 0x1, fill_success);
            assert_eq!(status, Status::Success);
            assert_eq!(buffer, [0xA5, 0xA5, 0, 0]);
        }
    }

    #[test]
    fn reports_the_platform_random_source_failure() {
        assert_eq!(
            generate_random_with(Some(AlgId::Rng), Some(&mut [0; 1]), 1, 0, fill_failure,),
            Status::NotImplemented
        );
    }
}
