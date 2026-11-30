//! Image-file format values declared by `D3DXIMAGE_FILEFORMAT` in `dlls/dx8vb/dx8vb.idl`.

/// Values of the `D3DXIMAGE_FILEFORMAT` IDL enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum D3dxImageFileFormat {
    Bmp = 0,
    Jpg = 1,
    Tga = 2,
    Png = 3,
    Dds = 4,
    Ppm = 5,
    Dib = 6,
    ForceDword = 0x7fff_ffff,
}

#[cfg(test)]
mod tests {
    use super::D3dxImageFileFormat;

    #[test]
    fn values_match_the_idl_enum() {
        assert_eq!(D3dxImageFileFormat::Bmp as i32, 0);
        assert_eq!(D3dxImageFileFormat::Jpg as i32, 1);
        assert_eq!(D3dxImageFileFormat::Tga as i32, 2);
        assert_eq!(D3dxImageFileFormat::Png as i32, 3);
        assert_eq!(D3dxImageFileFormat::Dds as i32, 4);
        assert_eq!(D3dxImageFileFormat::Ppm as i32, 5);
        assert_eq!(D3dxImageFileFormat::Dib as i32, 6);
        assert_eq!(D3dxImageFileFormat::ForceDword as i32, 0x7fff_ffff);
    }
}
