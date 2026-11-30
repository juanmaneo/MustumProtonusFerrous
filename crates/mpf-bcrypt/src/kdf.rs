//! The PBKDF2 argument checks of Wine's `dlls/bcrypt/bcrypt_main.c`: the
//! checks of `BCryptDeriveKeyPBKDF2` and the buffer parsing of the PBKDF2
//! branch of `BCryptKeyDerivation`. The derivation itself is SymCrypt's and is
//! not ported.

use crate::algorithm::{AlgId, Algorithm};
use crate::wide::wcs_eq;
use crate::Status;

/// The `BCRYPT_ALG_HANDLE_HMAC_FLAG` bit of an open provider.
const HMAC_FLAG: u32 = 0x08;

/// The iteration count of `key_derivation_pbkdf2` when no `KDF_ITERATION_COUNT`
/// buffer is given.
pub const DEFAULT_ITERATIONS: u64 = 10000;

/// The `KDF_HASH_ALGORITHM` buffer type.
pub const KDF_HASH_ALGORITHM: u32 = 0x00;
/// The `KDF_SALT` buffer type.
pub const KDF_SALT: u32 = 0x0f;
/// The `KDF_ITERATION_COUNT` buffer type.
pub const KDF_ITERATION_COUNT: u32 = 0x10;

/// The hashes that `get_hmac_from_hash` and `get_mac_from_alg` map to an HMAC.
const HMAC_HASHES: [AlgId; 4] = [AlgId::Sha1, AlgId::Sha256, AlgId::Sha384, AlgId::Sha512];

/// One buffer of a `BCryptBufferDesc` that PBKDF2 reads, with the data it reads
/// from `pvBuffer` and `cbBuffer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KdfBuffer<'a> {
    /// A `KDF_HASH_ALGORITHM` buffer with a wide hash name. `None` is a NULL pointer.
    HashAlgorithm(Option<&'a [u16]>),
    /// A `KDF_SALT` buffer.
    Salt(&'a [u8]),
    /// A `KDF_ITERATION_COUNT` buffer, which must hold a `UINT64`.
    IterationCount(&'a [u8]),
    /// Any other buffer type, which PBKDF2 ignores.
    Other,
}

/// The PBKDF2 parameters that `key_derivation_pbkdf2` passes to SymCrypt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pbkdf2Params<'a> {
    pub hash: AlgId,
    pub salt: &'a [u8],
    pub iterations: u64,
}

/// Maps a wide hash name to the hash whose HMAC PBKDF2 uses, as Wine's
/// `get_hmac_from_hash` does. Only SHA-1, SHA-256, SHA-384 and SHA-512 map.
pub fn hmac_hash_from_name(name: Option<&[u16]>) -> Option<AlgId> {
    let name = name?;
    HMAC_HASHES
        .into_iter()
        .find(|id| wcs_eq(name, id.builtin().name))
}

/// Checks the arguments of `BCryptDeriveKeyPBKDF2` before SymCrypt runs, in
/// Wine's order: the provider must be open with the HMAC flag, the iteration
/// count must be non-zero, and the hash must be one that has an HMAC. Returns
/// the hash.
pub fn derive_key_pbkdf2_checks(alg: Option<&Algorithm>, iterations: u64) -> Result<AlgId, Status> {
    let alg = alg
        .filter(|alg| alg.flags & HMAC_FLAG != 0)
        .ok_or(Status::InvalidHandle)?;
    if iterations == 0 {
        return Err(Status::InvalidParameter);
    }
    HMAC_HASHES
        .contains(&alg.id)
        .then_some(alg.id)
        .ok_or(Status::NotSupported)
}

/// Parses the buffers of a PBKDF2 `BCryptKeyDerivation` call, as
/// `key_derivation_pbkdf2` does. A later buffer of the same type replaces an
/// earlier one. An iteration count buffer that is not 8 bytes is rejected at
/// once. A missing or unsupported hash is rejected after all buffers are read.
///
/// Wine does not reject zero iterations on this path, so the count is passed on
/// as given.
pub fn pbkdf2_params<'a>(buffers: &[KdfBuffer<'a>]) -> Result<Pbkdf2Params<'a>, Status> {
    let mut hash = None;
    let mut salt: &[u8] = &[];
    let mut iterations = DEFAULT_ITERATIONS;
    for buffer in buffers {
        match *buffer {
            KdfBuffer::HashAlgorithm(name) => hash = hmac_hash_from_name(name),
            KdfBuffer::Salt(bytes) => salt = bytes,
            KdfBuffer::IterationCount(bytes) => {
                let bytes: [u8; 8] = bytes.try_into().map_err(|_| Status::InvalidParameter)?;
                iterations = u64::from_le_bytes(bytes);
            }
            KdfBuffer::Other => {}
        }
    }
    let hash = hash.ok_or(Status::InvalidParameter)?;
    Ok(Pbkdf2Params {
        hash,
        salt,
        iterations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HMAC: u32 = HMAC_FLAG;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    #[test]
    fn hash_names_map_to_hmac_hashes_only() {
        assert_eq!(hmac_hash_from_name(Some(&wide("SHA1"))), Some(AlgId::Sha1));
        assert_eq!(
            hmac_hash_from_name(Some(&wide("SHA256"))),
            Some(AlgId::Sha256)
        );
        assert_eq!(
            hmac_hash_from_name(Some(&wide("SHA384"))),
            Some(AlgId::Sha384)
        );
        assert_eq!(
            hmac_hash_from_name(Some(&wide("SHA512"))),
            Some(AlgId::Sha512)
        );
        assert_eq!(hmac_hash_from_name(Some(&wide("MD5"))), None);
        assert_eq!(hmac_hash_from_name(Some(&wide("sha1"))), None);
        assert_eq!(hmac_hash_from_name(None), None);
    }

    #[test]
    fn derive_checks_need_an_hmac_handle_first() {
        assert_eq!(
            derive_key_pbkdf2_checks(None, 1),
            Err(Status::InvalidHandle)
        );
        let plain = Algorithm::new(AlgId::Sha1, 0);
        assert_eq!(
            derive_key_pbkdf2_checks(Some(&plain), 0),
            Err(Status::InvalidHandle)
        );
    }

    #[test]
    fn derive_checks_reject_zero_iterations_before_the_hash() {
        let aes = Algorithm::new(AlgId::Aes, HMAC);
        assert_eq!(
            derive_key_pbkdf2_checks(Some(&aes), 0),
            Err(Status::InvalidParameter)
        );
        let sha1 = Algorithm::new(AlgId::Sha1, HMAC);
        assert_eq!(
            derive_key_pbkdf2_checks(Some(&sha1), 0),
            Err(Status::InvalidParameter)
        );
    }

    #[test]
    fn derive_checks_accept_sha_hmac_handles() {
        let sha256 = Algorithm::new(AlgId::Sha256, HMAC);
        assert_eq!(
            derive_key_pbkdf2_checks(Some(&sha256), 1),
            Ok(AlgId::Sha256)
        );
        let aes = Algorithm::new(AlgId::Aes, HMAC);
        assert_eq!(
            derive_key_pbkdf2_checks(Some(&aes), 1),
            Err(Status::NotSupported)
        );
        let md5 = Algorithm::new(AlgId::Md5, HMAC);
        assert_eq!(
            derive_key_pbkdf2_checks(Some(&md5), 1),
            Err(Status::NotSupported)
        );
    }

    #[test]
    fn no_buffers_is_rejected_for_lack_of_a_hash() {
        assert_eq!(pbkdf2_params(&[]), Err(Status::InvalidParameter));
    }

    #[test]
    fn defaults_apply_when_salt_and_count_are_absent() {
        let name = wide("SHA1");
        let params = pbkdf2_params(&[KdfBuffer::HashAlgorithm(Some(&name))]).unwrap();
        assert_eq!(
            params,
            Pbkdf2Params {
                hash: AlgId::Sha1,
                salt: &[],
                iterations: DEFAULT_ITERATIONS,
            }
        );
    }

    #[test]
    fn iteration_count_is_a_little_endian_u64() {
        let name = wide("SHA256");
        let count = 0x0102_0304_0506_0708u64.to_le_bytes();
        let params = pbkdf2_params(&[
            KdfBuffer::HashAlgorithm(Some(&name)),
            KdfBuffer::IterationCount(&count),
        ])
        .unwrap();
        assert_eq!(params.iterations, 0x0102_0304_0506_0708);
    }

    #[test]
    fn iteration_count_of_the_wrong_size_is_rejected_at_once() {
        let name = wide("SHA1");
        let short = 25u32.to_le_bytes();
        assert_eq!(
            pbkdf2_params(&[
                KdfBuffer::HashAlgorithm(Some(&name)),
                KdfBuffer::IterationCount(&short),
            ]),
            Err(Status::InvalidParameter)
        );
    }

    #[test]
    fn zero_iterations_pass_through_on_the_buffer_path() {
        let name = wide("SHA1");
        let count = 0u64.to_le_bytes();
        let params = pbkdf2_params(&[
            KdfBuffer::HashAlgorithm(Some(&name)),
            KdfBuffer::IterationCount(&count),
        ])
        .unwrap();
        assert_eq!(params.iterations, 0);
    }

    #[test]
    fn later_buffers_replace_earlier_ones() {
        let sha1 = wide("SHA1");
        let md5 = wide("MD5");
        let sha512 = wide("SHA512");
        let salt_a = b"first";
        let salt_b = b"second";
        let params = pbkdf2_params(&[
            KdfBuffer::HashAlgorithm(Some(&sha1)),
            KdfBuffer::Salt(salt_a),
            KdfBuffer::HashAlgorithm(Some(&sha512)),
            KdfBuffer::Salt(salt_b),
            KdfBuffer::Other,
        ])
        .unwrap();
        assert_eq!(params.hash, AlgId::Sha512);
        assert_eq!(params.salt, salt_b);

        assert_eq!(
            pbkdf2_params(&[
                KdfBuffer::HashAlgorithm(Some(&sha1)),
                KdfBuffer::HashAlgorithm(Some(&md5)),
            ]),
            Err(Status::InvalidParameter)
        );
        assert_eq!(
            pbkdf2_params(&[KdfBuffer::HashAlgorithm(None)]),
            Err(Status::InvalidParameter)
        );
    }
}
