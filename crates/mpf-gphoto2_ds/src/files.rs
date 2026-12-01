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

    /// Splits the stored camera path the way Wine's `open_file` does: the
    /// filename is separated at the final slash, leaving root-level files in
    /// the empty camera folder.
    pub fn camera_location(&self) -> Option<(&str, &str)> {
        self.path.rsplit_once('/')
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraFileType {
    Normal,
    Preview,
}

/// Failure statuses of Wine's file Unix calls (`STATUS_NO_MORE_FILES`,
/// `STATUS_NO_SUCH_FILE`, `STATUS_BUFFER_TOO_SMALL`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileAccessStatus {
    NoMoreFiles,
    NoSuchFile,
    BufferTooSmall,
}

/// A camera backend failure; Wine reports every such failure as `STATUS_NO_SUCH_FILE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraBackendError {
    CameraFileGet,
}

/// The camera operation used by Wine's `open_file` Unix call.
pub trait CameraFileReader {
    fn get_file(
        &mut self,
        folder: &str,
        name: &str,
        file_type: CameraFileType,
    ) -> Result<Vec<u8>, CameraBackendError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenedCameraFile {
    data: Vec<u8>,
}

impl OpenedCameraFile {
    pub fn size(&self) -> usize {
        self.data.len()
    }

    /// Copies the whole camera file, matching Wine's all-or-nothing size
    /// check before `memcpy` in `get_file_data`.
    pub fn copy_data_into(&self, buffer: &mut [u8]) -> Result<usize, FileAccessStatus> {
        if self.data.len() > buffer.len() {
            return Err(FileAccessStatus::BufferTooSmall);
        }
        buffer[..self.data.len()].copy_from_slice(&self.data);
        Ok(self.data.len())
    }
}

/// Opens one entry from a previously enumerated camera file list.
pub fn open_camera_file(
    files: &[CameraFile],
    index: usize,
    preview: bool,
    reader: &mut impl CameraFileReader,
) -> Result<OpenedCameraFile, FileAccessStatus> {
    let file = files.get(index).ok_or(FileAccessStatus::NoMoreFiles)?;
    let (folder, name) = file.camera_location().ok_or(FileAccessStatus::NoSuchFile)?;
    let file_type = if preview {
        CameraFileType::Preview
    } else {
        CameraFileType::Normal
    };
    let data = reader
        .get_file(folder, name, file_type)
        .map_err(|_| FileAccessStatus::NoSuchFile)?;
    Ok(OpenedCameraFile { data })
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

    struct FakeReader {
        calls: Vec<(String, String, CameraFileType)>,
        result: Result<Vec<u8>, CameraBackendError>,
    }

    impl CameraFileReader for FakeReader {
        fn get_file(
            &mut self,
            folder: &str,
            name: &str,
            file_type: CameraFileType,
        ) -> Result<Vec<u8>, CameraBackendError> {
            self.calls.push((folder.into(), name.into(), file_type));
            self.result.clone()
        }
    }

    fn sample_files() -> Vec<CameraFile> {
        vec![
            CameraFile {
                path: "/top.JPG".into(),
            },
            CameraFile {
                path: "/DCIM/IMG_1.JPG".into(),
            },
        ]
    }

    #[test]
    fn open_splits_root_and_child_paths_and_passes_preview_type() {
        let mut reader = FakeReader {
            calls: vec![],
            result: Ok(vec![1, 2, 3]),
        };
        let files = sample_files();

        let root = open_camera_file(&files, 0, false, &mut reader).expect("root file should open");
        let child = open_camera_file(&files, 1, true, &mut reader).expect("child file should open");

        assert_eq!(root.size(), 3);
        assert_eq!(child.size(), 3);
        assert_eq!(
            reader.calls,
            vec![
                (String::new(), "top.JPG".to_string(), CameraFileType::Normal),
                (
                    "/DCIM".to_string(),
                    "IMG_1.JPG".to_string(),
                    CameraFileType::Preview
                ),
            ],
            "open_file should pass the folder before the last slash and the preview flag"
        );
    }

    #[test]
    fn open_past_end_reports_no_more_files_without_calling_camera() {
        let mut reader = FakeReader {
            calls: vec![],
            result: Ok(vec![]),
        };
        let files = sample_files();

        assert_eq!(
            open_camera_file(&files, files.len(), false, &mut reader),
            Err(FileAccessStatus::NoMoreFiles)
        );
        assert!(
            reader.calls.is_empty(),
            "no camera call should happen for a bad index"
        );
    }

    #[test]
    fn camera_backend_failure_reports_no_such_file() {
        let mut reader = FakeReader {
            calls: vec![],
            result: Err(CameraBackendError::CameraFileGet),
        };
        let files = sample_files();

        assert_eq!(
            open_camera_file(&files, 0, false, &mut reader),
            Err(FileAccessStatus::NoSuchFile),
            "a failed gp_camera_file_get should map to NO_SUCH_FILE"
        );
    }

    #[test]
    fn copy_data_is_all_or_nothing_like_get_file_data() {
        let mut reader = FakeReader {
            calls: vec![],
            result: Ok(vec![7, 8, 9]),
        };
        let files = sample_files();
        let opened = open_camera_file(&files, 0, false, &mut reader).expect("file should open");

        let mut exact = [0u8; 3];
        assert_eq!(opened.copy_data_into(&mut exact), Ok(3));
        assert_eq!(exact, [7, 8, 9]);

        let mut small = [0xffu8; 2];
        assert_eq!(
            opened.copy_data_into(&mut small),
            Err(FileAccessStatus::BufferTooSmall),
            "a buffer smaller than the file should fail"
        );
        assert_eq!(
            small,
            [0xff, 0xff],
            "a failed copy must not touch the buffer"
        );
    }
}
