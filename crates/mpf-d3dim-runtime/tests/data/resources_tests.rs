mod tests {
    use super::*;
    use crate::{bounded, checked, exact, root, text, write_new, EVIDENCE};

    fn fixture() -> Vec<u8> {
        let mut b = vec![0; 2560];
        b[..2].copy_from_slice(b"MZ");
        b[60..64].copy_from_slice(&64u32.to_le_bytes());
        b[64..68].copy_from_slice(b"PE\0\0");
        b[68..70].copy_from_slice(&0x014cu16.to_le_bytes());
        b[70..72].copy_from_slice(&1u16.to_le_bytes());
        b[84..86].copy_from_slice(&224u16.to_le_bytes());
        b[88..90].copy_from_slice(&0x010bu16.to_le_bytes());
        let dirs = 88 + 96;
        b[dirs + 16..dirs + 20].copy_from_slice(&4096u32.to_le_bytes());
        b[dirs + 20..dirs + 24].copy_from_slice(&1024u32.to_le_bytes());
        let section = 88 + 224;
        for (field, value) in [(12, 4096u32), (16, 2048), (20, 512)] {
            b[section + field..section + field + 4].copy_from_slice(&value.to_le_bytes());
        }
        for (depth, id) in [16u32, 1, 0].into_iter().enumerate() {
            let at = 512 + depth * 24;
            b[at + 14..at + 16].copy_from_slice(&1u16.to_le_bytes());
            b[at + 16..at + 20].copy_from_slice(&id.to_le_bytes());
            let child = ((depth + 1) * 24) as u32 | if depth < 2 { 0x80000000 } else { 0 };
            b[at + 20..at + 24].copy_from_slice(&child.to_le_bytes());
        }
        b[584..588].copy_from_slice(&4184u32.to_le_bytes());
        b[588..592].copy_from_slice(&(VERSION_LEN as u32).to_le_bytes());
        b[600..600 + VERSION_LEN].copy_from_slice(&version(false));
        b
    }

    #[test]
    fn static_audit_rejects_tree_metadata_payload_and_padding_changes() {
        let b = fixture();
        assert_eq!(offset(&b).unwrap(), 600);
        audit(&b).unwrap();
        let changed = altered(&b).unwrap();
        assert!(audit(&changed).is_err());
        assert_eq!(&changed[600..600 + VERSION_LEN], version(true));
        for depth in 0..3 {
            for relative in 0..12 {
                let at = 512 + depth * 24 + relative;
                let mut bad = b.clone();
                bad[at] ^= 1;
                assert!(
                    audit(&bad).is_err(),
                    "directory={depth} prefix offset={relative}"
                );
            }
        }
        for at in [
            524, 526, 528, 535, 552, 576, 583, 588, 592, 596, 600, 638, 692, 728, 900,
        ] {
            let mut bad = b.clone();
            bad[at] ^= 1;
            assert!(audit(&bad).is_err(), "offset={at}");
        }
        for at in 600..600 + VERSION_LEN {
            let mut bad = b.clone();
            bad[at] ^= 1;
            assert!(audit(&bad).is_err(), "payload offset={at}");
        }
        for length in [0, 64, 512, 599, 600 + VERSION_LEN - 1] {
            assert!(audit(&b[..length]).is_err());
        }
    }

    #[test]
    fn full_version_is_source_constructed_with_one_meaningful_mutation() {
        let b = version(false);
        assert_eq!(b.len(), VERSION_LEN);
        assert_eq!(VERSION_LEN, 936);
        assert_eq!(word(&b, 0).unwrap(), VERSION_LEN as u16);
        assert_eq!(word(&b, 2).unwrap(), 52);
        assert_eq!(word(&b, 92).unwrap(), 776);
        assert_eq!(word(&b, 128).unwrap(), 740);
        assert_eq!(word(&b, 868).unwrap(), 68);
        assert_eq!(word(&b, 900).unwrap(), 36);
        assert_eq!(
            &b[40..92],
            &FIXED
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect::<Vec<_>>()
        );
        assert!(b
            .windows(utf16("040904B0").len())
            .any(|w| w == utf16("040904B0")));
        assert!(!b
            .windows(utf16("000004B0").len())
            .any(|w| w == utf16("000004B0")));
        for (key, value) in STRINGS {
            for needle in [utf16(key), utf16(value)] {
                assert!(b.windows(needle.len()).any(|w| w == needle));
            }
        }
        let changed = version(true);
        let differences = b
            .iter()
            .zip(&changed)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        assert_eq!(differences, [268]);
        assert_eq!(b[268], b'W');
        assert_eq!(changed[268], b'X');
        assert_ne!(trace(false), trace(true));
        assert_eq!(trace(false).lines().count(), 31);
        assert_eq!(
            trace(false)
                .lines()
                .filter(|l| l.starts_with("resource mode="))
                .count(),
            12
        );
        for short in [&[][..], &b[..64]] {
            assert!(offset(short).is_err());
        }
    }

    #[test]
    fn source_constructed_payload_has_the_independently_verified_sha256() {
        let root = root().unwrap();
        let work = crate::sandbox::fresh_in(&root, EVIDENCE, "resource-sha").unwrap();
        let result = (|| -> Result<()> {
            let path = work.join("version.bin");
            write_new(&path, version(false))?;
            checked(
                bounded(
                    &root,
                    &work,
                    std::ffi::OsStr::new("/usr/bin/sha256sum"),
                    "10s",
                )
                .arg(&path),
                &work,
                "sha256",
            )?;
            exact(
                &format!("{}  {}\n", VERSION_SHA256, path.display()),
                &text(&work.join("sha256.stdout"))?,
            )
        })();
        let _ = std::fs::remove_dir_all(&work);
        result.unwrap();
    }
}
