//! Portable image-transfer data shaping from `ds_image.c`.
//!
//! JPEG parsing itself is external to this crate. The caller supplies the
//! already-decoded scanlines that Wine's libjpeg calls would have produced.

use crate::{
    Gphoto2DataSource, STATE_TRANSFERRING, STATE_TRANSFER_READY, TWCC_OPERATIONERROR,
    TWCC_SEQERROR, TWCC_SUCCESS, TWCP_NONE, TWPT_RGB, TWRC_FAILURE, TWRC_SUCCESS, TWRC_XFERDONE,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    /// Number of interleaved output components per pixel.
    pub components: u8,
    /// Interleaved rows in top-to-bottom order, as returned from libjpeg.
    pub pixels: Vec<u8>,
}

impl DecodedImage {
    pub fn new(width: u32, height: u32, components: u8, pixels: Vec<u8>) -> Option<Self> {
        let expected = checked_image_bytes(width as usize, height as usize, components as usize)?;
        if width == 0 || height == 0 || components == 0 || pixels.len() < expected {
            return None;
        }
        Some(Self {
            width,
            height,
            components,
            pixels,
        })
    }
}

fn checked_image_bytes(width: usize, height: usize, components: usize) -> Option<usize> {
    width.checked_mul(height)?.checked_mul(components)
}

fn checked_row_bytes(width: usize, components: usize) -> Option<usize> {
    width.checked_mul(components)
}

fn checked_scanline_offset(scanline: usize, row_bytes: usize) -> Option<usize> {
    scanline.checked_mul(row_bytes)
}

fn padded_dib_layout(raw_row_bytes: usize, height: usize) -> Option<(usize, usize)> {
    let bytes_per_line = raw_row_bytes.checked_add(3).map(|value| value & !3)?;
    let total = bytes_per_line.checked_mul(height)?;
    Some((bytes_per_line, total))
}

#[derive(Debug)]
struct MemoryTransferPlan {
    transfer: MemoryTransfer,
    rows: Vec<std::ops::Range<usize>>,
    next_scanline: usize,
    clear_buffer: bool,
    completed: bool,
}

fn prepare_memory_transfer_buffer(buffer: &mut [u8], plan: &MemoryTransferPlan) {
    if plan.clear_buffer {
        buffer.fill(0);
    }
}

fn failed_memory_transfer(condition_code: u16) -> MemoryTransfer {
    MemoryTransfer {
        return_code: TWRC_FAILURE,
        condition_code,
        compression: TWCP_NONE,
        bytes_per_row: 0,
        columns: 0,
        rows: 0,
        x_offset: 0,
        y_offset: 0,
        bytes_written: 0,
    }
}

fn plan_memory_transfer(
    width: usize,
    height: usize,
    components: usize,
    pixels_len: usize,
    scanline: usize,
    buffer_len: usize,
) -> MemoryTransferPlan {
    let mut rows = Vec::new();
    let Some(row_bytes) = checked_row_bytes(width, components) else {
        return MemoryTransferPlan {
            transfer: failed_memory_transfer(TWCC_OPERATIONERROR),
            rows,
            next_scanline: scanline,
            clear_buffer: false,
            completed: false,
        };
    };

    let mut next_scanline = scanline;
    let mut written = 0usize;
    while next_scanline < height && buffer_len.saturating_sub(written) > row_bytes {
        let Some(start) = checked_scanline_offset(next_scanline, row_bytes) else {
            return MemoryTransferPlan {
                transfer: failed_memory_transfer(TWCC_OPERATIONERROR),
                rows,
                next_scanline,
                clear_buffer: true,
                completed: false,
            };
        };
        let Some(end) = start.checked_add(row_bytes) else {
            return MemoryTransferPlan {
                transfer: failed_memory_transfer(TWCC_OPERATIONERROR),
                rows,
                next_scanline,
                clear_buffer: true,
                completed: false,
            };
        };
        if end > pixels_len {
            return MemoryTransferPlan {
                transfer: failed_memory_transfer(TWCC_OPERATIONERROR),
                rows,
                next_scanline,
                clear_buffer: true,
                completed: false,
            };
        }
        rows.push(start..end);
        next_scanline += 1;
        written += row_bytes;
    }

    let completed = next_scanline == height;
    MemoryTransferPlan {
        transfer: MemoryTransfer {
            return_code: if completed {
                TWRC_XFERDONE
            } else {
                TWRC_SUCCESS
            },
            condition_code: TWCC_SUCCESS,
            compression: TWCP_NONE,
            bytes_per_row: row_bytes as u32,
            columns: width as u32,
            rows: rows.len() as u32,
            x_offset: 0,
            y_offset: scanline as u32,
            bytes_written: written as u32,
        },
        rows,
        next_scanline,
        clear_buffer: true,
        completed,
    }
}

#[derive(Debug)]
struct NativeDibOutcome {
    return_code: u16,
    condition_code: u16,
    dib: Option<NativeDib>,
}

fn build_native_dib(
    width: usize,
    height: usize,
    components: usize,
    source_pixels: &[u8],
) -> NativeDibOutcome {
    let Some(raw_row_bytes) = checked_row_bytes(width, components) else {
        return NativeDibOutcome {
            return_code: TWRC_FAILURE,
            condition_code: TWCC_OPERATIONERROR,
            dib: None,
        };
    };
    let Some((bytes_per_line, total)) = padded_dib_layout(raw_row_bytes, height) else {
        return NativeDibOutcome {
            return_code: TWRC_FAILURE,
            condition_code: TWCC_OPERATIONERROR,
            dib: None,
        };
    };

    let mut pixels = vec![0; total];
    for y in 0..height {
        let source_start = y * raw_row_bytes;
        let source_row = &source_pixels[source_start..source_start + raw_row_bytes];
        let target_y = height - y - 1;
        let target_start = target_y * bytes_per_line;
        let target = &mut pixels[target_start..target_start + bytes_per_line];
        match components {
            1 => target[..width].copy_from_slice(source_row),
            components if components >= 3 => {
                for (src, dst) in source_row
                    .chunks_exact(components)
                    .zip(target.as_chunks_mut::<3>().0.iter_mut())
                {
                    dst[0] = src[2];
                    dst[1] = src[1];
                    dst[2] = src[0];
                }
            }
            _ => {}
        }
    }

    NativeDibOutcome {
        return_code: TWRC_XFERDONE,
        condition_code: TWCC_SUCCESS,
        dib: Some(NativeDib {
            width: width as u32,
            height: height as u32,
            bit_count: components as u16 * 8,
            bytes_per_line,
            pixels,
        }),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageInfo {
    pub x_resolution_whole: i16,
    pub x_resolution_frac: u16,
    pub y_resolution_whole: i16,
    pub y_resolution_frac: u16,
    pub image_width: u32,
    pub image_length: u32,
    pub samples_per_pixel: u16,
    pub bits_per_sample: [u16; 8],
    pub bits_per_pixel: u16,
    pub planar: bool,
    pub pixel_type: u16,
    pub compression: u16,
}

impl ImageInfo {
    fn from_jpeg(image: &DecodedImage) -> Self {
        // Wine's handler reports RGB regardless of the decompressor's component
        // count, as in the C body.
        Self {
            x_resolution_whole: -1,
            x_resolution_frac: 0,
            y_resolution_whole: -1,
            y_resolution_frac: 0,
            image_width: image.width,
            image_length: image.height,
            samples_per_pixel: 3,
            bits_per_sample: [8, 8, 8, 0, 0, 0, 0, 0],
            bits_per_pixel: 24,
            planar: false,
            pixel_type: TWPT_RGB,
            compression: TWCP_NONE,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryTransfer {
    pub return_code: u16,
    pub condition_code: u16,
    pub compression: u16,
    pub bytes_per_row: u32,
    pub columns: u32,
    pub rows: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub bytes_written: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeDib {
    pub width: u32,
    /// Wine's positive DIB height makes scanlines bottom-up.
    pub height: u32,
    pub bit_count: u16,
    pub bytes_per_line: usize,
    /// Pixel bytes only; the OS-owned BITMAPINFOHEADER/global handle is omitted.
    pub pixels: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImageSession {
    pub selected_index: Option<usize>,
    pub image: Option<DecodedImage>,
    pub scanline: u32,
}

impl ImageSession {
    pub fn is_loaded(&self) -> bool {
        self.image.is_some()
    }

    /// Models `_get_image_and_startup_jpeg` after the external file open/read
    /// and JPEG decode have completed successfully. It marks the first selected
    /// file consumed before accepting the decoded data, matching Wine's order.
    pub fn load_next(&mut self, source: &mut Gphoto2DataSource, image: DecodedImage) -> u16 {
        if self.image.is_some() {
            return TWRC_SUCCESS;
        }
        let Some(index) = source.download_flags.iter().position(|selected| *selected) else {
            source.state.condition_code = TWCC_SEQERROR;
            return TWRC_FAILURE;
        };
        source.download_flags[index] = false;
        self.selected_index = Some(index);
        self.scanline = 0;
        self.image = Some(image);
        TWRC_SUCCESS
    }

    /// Returns the fixed RGB metadata `GPHOTO2_ImageInfoGet` reports.
    pub fn image_info(
        &mut self,
        source: &mut Gphoto2DataSource,
        decoded_image: Option<DecodedImage>,
    ) -> (u16, Option<ImageInfo>) {
        if source.state.current_state != STATE_TRANSFER_READY
            && source.state.current_state != STATE_TRANSFERRING
        {
            source.state.condition_code = TWCC_SEQERROR;
            return (TWRC_FAILURE, None);
        }
        if self.image.is_none() {
            let Some(image) = decoded_image else {
                source.state.condition_code = TWCC_SEQERROR;
                return (TWRC_FAILURE, None);
            };
            if self.load_next(source, image) != TWRC_SUCCESS {
                return (TWRC_FAILURE, None);
            }
        }
        let result = ImageInfo::from_jpeg(self.image.as_ref().expect("loaded above"));
        (TWRC_SUCCESS, Some(result))
    }

    /// Copies whole decoded scanlines into the caller's buffer. Wine's C loop
    /// uses a strict `remaining > bytes_per_row` condition; an exactly one-row
    /// buffer therefore transfers zero rows, which is preserved here.
    pub fn memory_transfer(
        &mut self,
        source: &mut Gphoto2DataSource,
        buffer: &mut [u8],
    ) -> MemoryTransfer {
        if !(STATE_TRANSFER_READY..=STATE_TRANSFERRING).contains(&source.state.current_state) {
            source.state.condition_code = TWCC_SEQERROR;
            return failed_memory_transfer(TWCC_SEQERROR);
        }
        if source.state.current_state == STATE_TRANSFER_READY && self.image.is_none() {
            source.state.condition_code = TWCC_SEQERROR;
            return failed_memory_transfer(TWCC_SEQERROR);
        }
        let Some(image) = self.image.as_ref() else {
            // In state 7 with no open file, Wine returns XFERDONE.
            source.state.condition_code = TWCC_SUCCESS;
            return MemoryTransfer {
                return_code: TWRC_XFERDONE,
                condition_code: TWCC_SUCCESS,
                compression: TWCP_NONE,
                bytes_per_row: 0,
                columns: 0,
                rows: 0,
                x_offset: 0,
                y_offset: 0,
                bytes_written: 0,
            };
        };
        let plan = plan_memory_transfer(
            image.width as usize,
            image.height as usize,
            image.components as usize,
            image.pixels.len(),
            self.scanline as usize,
            buffer.len(),
        );
        prepare_memory_transfer_buffer(buffer, &plan);
        let mut written = 0;
        for row in &plan.rows {
            let row_len = row.end - row.start;
            buffer[written..written + row_len].copy_from_slice(&image.pixels[row.start..row.end]);
            written += row_len;
        }
        self.scanline = plan.next_scanline as u32;
        source.state.condition_code = plan.transfer.condition_code;
        if plan.completed {
            self.image = None;
            self.selected_index = None;
            self.scanline = 0;
        }
        plan.transfer
    }

    /// Builds the bottom-up, padded BGR DIB pixel array used by
    /// `GPHOTO2_ImageNativeXferGet`. DIB allocation/header handles are omitted.
    pub fn native_dib(&mut self, source: &mut Gphoto2DataSource) -> (u16, Option<NativeDib>) {
        if source.state.current_state != STATE_TRANSFER_READY {
            source.state.condition_code = TWCC_SEQERROR;
            return (TWRC_FAILURE, None);
        }
        let Some(image) = self.image.as_ref() else {
            source.state.condition_code = TWCC_OPERATIONERROR;
            return (TWRC_FAILURE, None);
        };
        let outcome = build_native_dib(
            image.width as usize,
            image.height as usize,
            image.components as usize,
            &image.pixels,
        );
        source.state.condition_code = outcome.condition_code;
        if outcome.return_code == TWRC_XFERDONE {
            self.image = None;
            self.selected_index = None;
            self.scanline = 0;
            source.state.current_state = STATE_TRANSFERRING;
        }
        (outcome.return_code, outcome.dib)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Gphoto2DataSource, STATE_OPEN};

    fn source_with_selected(count: usize) -> Gphoto2DataSource {
        let mut source = Gphoto2DataSource::new();
        source.state.current_state = STATE_TRANSFER_READY;
        source.state.file_count = count as u32;
        source.download_flags = vec![true; count];
        source
    }

    fn image(width: u32, height: u32, pixels: &[u8]) -> DecodedImage {
        DecodedImage::new(width, height, 3, pixels.to_vec()).unwrap()
    }

    #[test]
    fn checked_image_layout_helpers_reject_usize_overflow() {
        assert_eq!(checked_image_bytes(usize::MAX, 2, 1), None);
        assert_eq!(checked_image_bytes(1, usize::MAX, 2), None);
        assert_eq!(checked_image_bytes(2, 3, 4), Some(24));
        assert_eq!(checked_row_bytes(usize::MAX, 2), None);
        assert!(DecodedImage::new(u32::MAX, u32::MAX, u8::MAX, Vec::new()).is_none());
        assert_eq!(checked_scanline_offset(usize::MAX, 2), None);
        assert_eq!(padded_dib_layout(usize::MAX, 1), None);
        assert_eq!(padded_dib_layout(4, usize::MAX), None);

        assert_eq!(checked_row_bytes(usize::MAX, 1), Some(usize::MAX));
        assert_eq!(checked_scanline_offset(0, usize::MAX), Some(0));
        assert_eq!(padded_dib_layout(1, 2), Some((4, 8)));
    }

    #[test]
    fn memory_transfer_planner_handles_arithmetic_overflow_without_allocating() {
        let row_overflow = plan_memory_transfer(usize::MAX, 1, 2, 0, 0, usize::MAX);
        assert_eq!(row_overflow.transfer.return_code, TWRC_FAILURE);
        assert_eq!(row_overflow.transfer.condition_code, TWCC_OPERATIONERROR);
        assert_eq!(row_overflow.transfer.bytes_per_row, 0);
        assert!(row_overflow.rows.is_empty());
        assert!(!row_overflow.clear_buffer);
        let mut untouched_buffer = [0xaa; 3];
        prepare_memory_transfer_buffer(&mut untouched_buffer, &row_overflow);
        assert_eq!(untouched_buffer, [0xaa; 3]);

        let scanline_overflow =
            plan_memory_transfer(1, usize::MAX, 2, usize::MAX, usize::MAX - 1, 3);
        assert_eq!(scanline_overflow.transfer.return_code, TWRC_FAILURE);
        assert_eq!(
            scanline_overflow.transfer.condition_code,
            TWCC_OPERATIONERROR
        );
        assert!(scanline_overflow.clear_buffer);
        assert_eq!(scanline_overflow.next_scanline, usize::MAX - 1);

        let end_overflow = plan_memory_transfer(1, usize::MAX, 2, usize::MAX, usize::MAX / 2, 3);
        assert_eq!(end_overflow.transfer.return_code, TWRC_FAILURE);
        assert_eq!(end_overflow.transfer.condition_code, TWCC_OPERATIONERROR);
        assert!(end_overflow.clear_buffer);
        assert_eq!(end_overflow.next_scanline, usize::MAX / 2);
    }

    #[test]
    fn native_dib_builder_reports_layout_overflow_without_allocating() {
        let row_overflow = build_native_dib(usize::MAX, 1, 2, &[]);
        assert_eq!(row_overflow.return_code, TWRC_FAILURE);
        assert_eq!(row_overflow.condition_code, TWCC_OPERATIONERROR);
        assert!(row_overflow.dib.is_none());

        let total_overflow = build_native_dib(1, usize::MAX, 1, &[]);
        assert_eq!(total_overflow.return_code, TWRC_FAILURE);
        assert_eq!(total_overflow.condition_code, TWCC_OPERATIONERROR);
        assert!(total_overflow.dib.is_none());
    }

    #[test]
    fn image_info_matches_c_rgb_metadata() {
        let mut source = source_with_selected(1);
        let mut session = ImageSession::default();
        let (rc, info) = session.image_info(&mut source, Some(image(2, 1, &[1, 2, 3, 4, 5, 6])));
        assert_eq!(rc, TWRC_SUCCESS);
        assert_eq!(
            info.unwrap(),
            ImageInfo {
                x_resolution_whole: -1,
                x_resolution_frac: 0,
                y_resolution_whole: -1,
                y_resolution_frac: 0,
                image_width: 2,
                image_length: 1,
                samples_per_pixel: 3,
                bits_per_sample: [8, 8, 8, 0, 0, 0, 0, 0],
                bits_per_pixel: 24,
                planar: false,
                pixel_type: TWPT_RGB,
                compression: TWCP_NONE,
            }
        );
        assert!(!source.download_flags[0]);
    }

    #[test]
    fn native_transfer_flips_rows_and_converts_rgb_to_padded_bgr() {
        let mut source = source_with_selected(1);
        let mut session = ImageSession::default();
        session.load_next(&mut source, image(1, 2, &[1, 2, 3, 4, 5, 6]));
        let (rc, dib) = session.native_dib(&mut source);
        assert_eq!(rc, TWRC_XFERDONE);
        let dib = dib.unwrap();
        assert_eq!(
            (dib.width, dib.height, dib.bit_count, dib.bytes_per_line),
            (1, 2, 24, 4)
        );
        assert_eq!(dib.pixels, vec![6, 5, 4, 0, 3, 2, 1, 0]);
        assert_eq!(source.state.current_state, STATE_TRANSFERRING);
    }

    #[test]
    fn memory_transfer_preserves_strict_one_row_buffer_edge() {
        let mut source = source_with_selected(1);
        let mut session = ImageSession::default();
        session.load_next(&mut source, image(1, 2, &[1, 2, 3, 4, 5, 6]));
        let mut exact_row = [0xaa; 3];
        let first = session.memory_transfer(&mut source, &mut exact_row);
        assert_eq!(first.return_code, TWRC_SUCCESS);
        assert_eq!(first.rows, 0);
        assert_eq!(exact_row, [0, 0, 0]);
        assert_eq!(session.scanline, 0);

        let mut two_rows = [0; 7];
        let second = session.memory_transfer(&mut source, &mut two_rows);
        assert_eq!(second.return_code, TWRC_XFERDONE);
        assert_eq!(second.rows, 2);
        assert_eq!(second.bytes_written, 6);
        assert_eq!(two_rows, [1, 2, 3, 4, 5, 6, 0]);
    }

    #[test]
    fn transfer_without_a_selected_file_sets_sequence_error() {
        let mut source = source_with_selected(0);
        let mut session = ImageSession::default();
        assert_eq!(
            session.load_next(&mut source, image(1, 1, &[0, 0, 0])),
            TWRC_FAILURE
        );
        assert_eq!(source.state.condition_code, TWCC_SEQERROR);
        assert_eq!(source.state.current_state, STATE_OPEN + 2);
    }

    #[test]
    fn already_loaded_session_keeps_its_selected_photo_and_scanline() {
        let mut source = source_with_selected(2);
        source.download_flags[0] = false;
        let mut session = ImageSession::default();
        assert_eq!(
            session.load_next(&mut source, image(1, 1, &[1, 2, 3])),
            TWRC_SUCCESS
        );
        session.scanline = 4;

        assert_eq!(
            session.load_next(&mut source, image(1, 1, &[9, 9, 9])),
            TWRC_SUCCESS
        );
        assert_eq!(session.selected_index, Some(1));
        assert_eq!(session.scanline, 4);
        assert_eq!(session.image.as_ref().unwrap().pixels, [1, 2, 3]);
        assert_eq!(source.download_flags, [false, false]);
    }

    #[test]
    fn image_info_reuses_a_loaded_image_while_transferring() {
        let mut source = source_with_selected(1);
        let mut session = ImageSession::default();
        session.load_next(&mut source, image(2, 1, &[1, 2, 3, 4, 5, 6]));
        source.state.current_state = STATE_TRANSFERRING;

        let (code, info) = session.image_info(&mut source, None);
        assert_eq!(code, TWRC_SUCCESS);
        assert_eq!(info.unwrap().image_width, 2);
        assert_eq!(session.selected_index, Some(0));
    }

    #[test]
    fn memory_transfer_reports_state_and_malformed_scanline_errors() {
        let mut source = source_with_selected(0);
        let mut session = ImageSession::default();
        source.state.current_state = STATE_OPEN;
        let invalid_state = session.memory_transfer(&mut source, &mut [0; 8]);
        assert_eq!(invalid_state.return_code, TWRC_FAILURE);
        assert_eq!(invalid_state.condition_code, TWCC_SEQERROR);

        source.state.current_state = STATE_TRANSFER_READY;
        let no_file_in_ready_state = session.memory_transfer(&mut source, &mut [0; 8]);
        assert_eq!(no_file_in_ready_state.return_code, TWRC_FAILURE);
        assert_eq!(no_file_in_ready_state.condition_code, TWCC_SEQERROR);

        source.state.current_state = STATE_TRANSFERRING;
        let no_image = session.memory_transfer(&mut source, &mut [0; 8]);
        assert_eq!(no_image.return_code, TWRC_XFERDONE);
        assert_eq!(no_image.condition_code, TWCC_SUCCESS);

        source.state.current_state = STATE_TRANSFER_READY;
        session.image = Some(DecodedImage {
            width: 1,
            height: 1,
            components: 3,
            pixels: vec![1, 2],
        });
        let broken_row = session.memory_transfer(&mut source, &mut [0; 7]);
        assert_eq!(broken_row.return_code, TWRC_FAILURE);
        assert_eq!(broken_row.condition_code, TWCC_OPERATIONERROR);
        assert_eq!(source.state.condition_code, TWCC_OPERATIONERROR);

        session.image = Some(DecodedImage {
            width: 1,
            height: u32::MAX,
            components: 1,
            pixels: vec![1],
        });
        session.scanline = u32::MAX - 1;
        let out_of_range_scanline = session.memory_transfer(&mut source, &mut [0; 2]);
        assert_eq!(out_of_range_scanline.return_code, TWRC_FAILURE);
        assert_eq!(out_of_range_scanline.condition_code, TWCC_OPERATIONERROR);
    }

    #[test]
    fn memory_transfer_partial_rows_and_completion_reset_session_state() {
        let mut source = source_with_selected(1);
        let mut session = ImageSession::default();
        session.load_next(&mut source, image(1, 3, &[1, 2, 3, 4, 5, 6, 7, 8, 9]));

        let mut first_buffer = [0xaa; 4];
        let first = session.memory_transfer(&mut source, &mut first_buffer);
        assert_eq!(
            (first.return_code, first.rows, first.bytes_written),
            (TWRC_SUCCESS, 1, 3)
        );
        assert_eq!(first.y_offset, 0);
        assert_eq!(first_buffer, [1, 2, 3, 0]);
        assert_eq!(session.scanline, 1);

        let mut last_buffer = [0; 7];
        let last = session.memory_transfer(&mut source, &mut last_buffer);
        assert_eq!(
            (last.return_code, last.rows, last.bytes_written),
            (TWRC_XFERDONE, 2, 6)
        );
        assert_eq!(last.y_offset, 1);
        assert_eq!(last_buffer, [4, 5, 6, 7, 8, 9, 0]);
        assert!(session.image.is_none());
        assert_eq!(session.selected_index, None);
        assert_eq!(session.scanline, 0);
    }

    #[test]
    fn native_dib_grayscale_and_two_component_source_cases_are_preserved() {
        let mut source = source_with_selected(0);
        let mut session = ImageSession::default();
        assert_eq!(session.native_dib(&mut source), (TWRC_FAILURE, None));
        assert_eq!(source.state.condition_code, TWCC_OPERATIONERROR);

        session.image = Some(DecodedImage::new(2, 1, 1, vec![7, 8]).unwrap());
        let (code, gray) = session.native_dib(&mut source);
        assert_eq!(code, TWRC_XFERDONE);
        let gray = gray.unwrap();
        assert_eq!((gray.bit_count, gray.bytes_per_line), (8, 4));
        assert_eq!(gray.pixels, [7, 8, 0, 0]);

        source.state.current_state = STATE_TRANSFER_READY;
        session.image = Some(DecodedImage::new(1, 1, 2, vec![9, 10]).unwrap());
        let (code, two_component) = session.native_dib(&mut source);
        assert_eq!(code, TWRC_XFERDONE);
        let two_component = two_component.unwrap();
        assert_eq!(two_component.bit_count, 16);
        assert_eq!(two_component.pixels, [0, 0, 0, 0]);
    }

    #[test]
    fn native_dib_rejects_wrong_state_and_overflowing_allocation_size() {
        let mut source = source_with_selected(0);
        source.state.current_state = STATE_TRANSFERRING;
        let mut session = ImageSession {
            image: Some(image(1, 1, &[1, 2, 3])),
            ..ImageSession::default()
        };
        assert_eq!(session.native_dib(&mut source), (TWRC_FAILURE, None));
        assert_eq!(source.state.condition_code, TWCC_SEQERROR);

        source.state.current_state = STATE_TRANSFER_READY;
        session.image = Some(DecodedImage {
            width: u32::MAX,
            height: u32::MAX,
            components: u8::MAX,
            pixels: Vec::new(),
        });
        assert_eq!(session.native_dib(&mut source), (TWRC_FAILURE, None));
        assert_eq!(source.state.condition_code, TWCC_OPERATIONERROR);
    }

    #[test]
    fn image_info_fails_when_decoded_input_has_no_selected_camera_file() {
        let mut source = source_with_selected(0);
        let mut session = ImageSession::default();
        let (return_code, result) = session.image_info(&mut source, Some(image(1, 1, &[1, 2, 3])));

        assert_eq!(return_code, TWRC_FAILURE);
        assert_eq!(result, None);
        assert_eq!(source.state.condition_code, TWCC_SEQERROR);
        assert!(!session.is_loaded());
    }

    #[test]
    fn native_dib_converts_first_three_components_and_ignores_extras() {
        let mut source = source_with_selected(0);
        let mut session = ImageSession {
            image: Some(DecodedImage::new(1, 1, 4, vec![10, 20, 30, 40]).unwrap()),
            ..ImageSession::default()
        };

        let (return_code, dib) = session.native_dib(&mut source);
        assert_eq!(return_code, TWRC_XFERDONE);
        let dib = dib.unwrap();
        assert_eq!(dib.bit_count, 32);
        assert_eq!(dib.bytes_per_line, 4);
        assert_eq!(dib.pixels, [30, 20, 10, 0]);
        assert_eq!(source.state.current_state, STATE_TRANSFERRING);
        assert!(!session.is_loaded());
    }
}
