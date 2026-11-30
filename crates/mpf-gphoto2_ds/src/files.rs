//! Portable file-list behavior from `unixlib.c` and the camera UI.

/// A camera folder listing in libgphoto2 enumeration order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CameraFolder {
    pub files: Vec<String>,
    pub folders: Vec<(String, CameraFolder)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CameraFile {
    /// Wine's stored full camera path (for example `/DCIM/IMG_0001.JPG`).
    pub path: String,
}

impl CameraFile {
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }
}

/// Wine accepts only the two case-sensitive JPEG suffixes in `load_filesystem`.
pub fn is_supported_jpeg(name: &str) -> bool {
    name.rfind('.')
        .is_some_and(|dot| matches!(&name[dot..], ".jpg" | ".JPG"))
}

/// Creates the exact folder/name concatenation used by `unixlib.c`.
/// At root (`"/"`), the source uses an empty folder prefix and produces `/name`.
pub fn camera_path(folder: &str, name: &str) -> String {
    let prefix = if folder.as_bytes().get(1).copied().unwrap_or(0) != 0 {
        folder
    } else {
        ""
    };
    format!("{prefix}/{name}")
}

/// Recursively flattens camera files, retaining enumeration order and filtering
/// to `.jpg`/`.JPG` names exactly as Wine does.
pub fn camera_file_list(root: &CameraFolder) -> Vec<CameraFile> {
    fn visit(folder_name: &str, folder: &CameraFolder, files: &mut Vec<CameraFile>) {
        for name in &folder.files {
            if is_supported_jpeg(name) {
                files.push(CameraFile {
                    path: camera_path(folder_name, name),
                });
            }
        }
        for (name, child) in &folder.folders {
            let child_path = camera_path(folder_name, name);
            visit(&child_path, child, files);
        }
    }

    let mut files = Vec::new();
    visit("/", root, &mut files);
    files
}

/// Copies a C-style filename into `buffer`, including a final NUL when its size
/// is nonzero. Returns the number of copied filename bytes, excluding NUL.
pub fn file_name_into(file: &CameraFile, buffer: &mut [u8]) -> usize {
    if buffer.is_empty() {
        return 0;
    }
    let name = file.name().as_bytes();
    let count = name.len().min(buffer.len() - 1);
    buffer[..count].copy_from_slice(&name[..count]);
    buffer[count] = 0;
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_suffix_filter_is_case_sensitive_and_uses_last_dot() {
        assert!(is_supported_jpeg("photo.jpg"));
        assert!(is_supported_jpeg("photo.JPG"));
        assert!(!is_supported_jpeg("photo.jpeg"));
        assert!(!is_supported_jpeg("photo.Jpg"));
        assert!(!is_supported_jpeg("photo.jpg.tmp"));
        assert!(!is_supported_jpeg("nodot"));
    }

    #[test]
    fn recursive_list_uses_wine_root_and_child_path_rules() {
        let tree = CameraFolder {
            files: vec!["top.JPG".into(), "ignored.png".into()],
            folders: vec![(
                "DCIM".into(),
                CameraFolder {
                    files: vec!["nested.jpg".into()],
                    folders: vec![],
                },
            )],
        };
        assert_eq!(
            camera_file_list(&tree),
            vec![
                CameraFile {
                    path: "/top.JPG".into()
                },
                CameraFile {
                    path: "/DCIM/nested.jpg".into()
                },
            ]
        );
    }

    #[test]
    fn get_file_name_obeys_size_minus_nul_contract() {
        let file = CameraFile {
            path: "/DCIM/IMG_1.JPG".into(),
        };
        let mut full = [0xff; 16];
        assert_eq!(file_name_into(&file, &mut full), 9);
        assert_eq!(&full[..10], b"IMG_1.JPG\0");

        let mut short = [0xff; 5];
        assert_eq!(file_name_into(&file, &mut short), 4);
        assert_eq!(&short, b"IMG_\0");

        assert_eq!(file_name_into(&file, &mut []), 0);
    }
}
