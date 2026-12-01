//! Build-contract subset of Wine `dlls/d3d10` plus deterministic state-block masks.
//!
//! The mask behavior follows Wine's `dlls/d3d10/stateblock.c` and
//! `dlls/d3d10/tests/device.c`.
pub const MODULE: &str = "d3d10.dll";
pub const IMPORTS: &str = "uuid d3d10core d3dcompiler_39 dxgi wined3d";
pub const EXPORT_DECLARATIONS: usize = 29;
pub const STUB_DECLARATIONS: usize = 4;
pub const BUILD_INPUTS: usize = 7;

/// Byte size and field ordering of `D3D10_STATE_BLOCK_MASK`.
pub const STATE_BLOCK_MASK_SIZE: usize = 76;

/// State categories accepted by the D3D10 state-block mask helpers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StateType {
    SoBuffers,
    OmRenderTargets,
    OmDepthStencilState,
    OmBlendState,
    Vs,
    VsSamplers,
    VsShaderResources,
    VsConstantBuffers,
    Gs,
    GsSamplers,
    GsShaderResources,
    GsConstantBuffers,
    Ps,
    PsSamplers,
    PsShaderResources,
    PsConstantBuffers,
    IaVertexBuffers,
    IaIndexBuffer,
    IaInputLayout,
    IaPrimitiveTopology,
    RsViewports,
    RsScissorRects,
    RsRasterizerState,
    Predication,
}

impl StateType {
    const fn layout(self) -> (usize, usize) {
        match self {
            Self::SoBuffers => (0, 1),
            Self::OmRenderTargets => (1, 1),
            Self::OmDepthStencilState => (2, 1),
            Self::OmBlendState => (3, 1),
            Self::Vs => (4, 1),
            Self::VsSamplers => (5, 16),
            Self::VsShaderResources => (7, 128),
            Self::VsConstantBuffers => (23, 14),
            Self::Gs => (25, 1),
            Self::GsSamplers => (26, 16),
            Self::GsShaderResources => (28, 128),
            Self::GsConstantBuffers => (44, 14),
            Self::Ps => (46, 1),
            Self::PsSamplers => (47, 16),
            Self::PsShaderResources => (49, 128),
            Self::PsConstantBuffers => (65, 14),
            Self::IaVertexBuffers => (67, 16),
            Self::IaIndexBuffer => (69, 1),
            Self::IaInputLayout => (70, 1),
            Self::IaPrimitiveTopology => (71, 1),
            Self::RsViewports => (72, 1),
            Self::RsScissorRects => (73, 1),
            Self::RsRasterizerState => (74, 1),
            Self::Predication => (75, 1),
        }
    }
}

/// Error returned when a capture range or category is invalid.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidCaptureRange;

/// A D3D10 state-block mask, stored in the byte layout used by Wine's
/// `D3D10_STATE_BLOCK_MASK` implementation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(transparent)]
pub struct StateBlockMask([u8; STATE_BLOCK_MASK_SIZE]);

impl Default for StateBlockMask {
    fn default() -> Self {
        Self::disabled()
    }
}

impl StateBlockMask {
    /// Create a mask with every capture bit disabled.
    pub const fn disabled() -> Self {
        Self([0; STATE_BLOCK_MASK_SIZE])
    }

    /// Create a mask with every capture bit enabled, including unused high bits
    /// in the final bytes, matching Wine's `D3D10StateBlockMaskEnableAll`.
    pub const fn enabled() -> Self {
        Self([u8::MAX; STATE_BLOCK_MASK_SIZE])
    }

    /// Return the mask's raw bytes in D3D10 structure field order.
    pub const fn as_bytes(&self) -> &[u8; STATE_BLOCK_MASK_SIZE] {
        &self.0
    }

    /// Replace every bit with the value for an enabled mask.
    pub fn enable_all(&mut self) {
        self.0.fill(u8::MAX);
    }

    /// Clear every bit.
    pub fn disable_all(&mut self) {
        self.0.fill(0);
    }

    /// Enable `count` slots beginning at `start_idx` for `state_type`.
    ///
    /// As in Wine's helper, a zero-length range is accepted only when its start
    /// is within the category's slot range; a start at the end is invalid.
    pub fn enable_capture(
        &mut self,
        state_type: StateType,
        start_idx: usize,
        count: usize,
    ) -> Result<(), InvalidCaptureRange> {
        self.set_capture(state_type, start_idx, count, true)
    }

    /// Disable `count` slots beginning at `start_idx` for `state_type`.
    pub fn disable_capture(
        &mut self,
        state_type: StateType,
        start_idx: usize,
        count: usize,
    ) -> Result<(), InvalidCaptureRange> {
        self.set_capture(state_type, start_idx, count, false)
    }

    /// Return whether a category slot is selected. Out-of-range slots are false.
    pub fn get_setting(&self, state_type: StateType, idx: usize) -> bool {
        let (offset, slots) = state_type.layout();
        if idx >= slots {
            return false;
        }

        self.bit(offset, idx)
    }

    /// Bitwise exclusive difference of two masks.
    pub fn difference(&self, other: &Self) -> Self {
        Self(core::array::from_fn(|i| self.0[i] ^ other.0[i]))
    }

    /// Bitwise intersection of two masks.
    pub fn intersect(&self, other: &Self) -> Self {
        Self(core::array::from_fn(|i| self.0[i] & other.0[i]))
    }

    /// Bitwise union of two masks.
    pub fn union(&self, other: &Self) -> Self {
        Self(core::array::from_fn(|i| self.0[i] | other.0[i]))
    }

    fn set_capture(
        &mut self,
        state_type: StateType,
        start_idx: usize,
        count: usize,
        enabled: bool,
    ) -> Result<(), InvalidCaptureRange> {
        let (offset, slots) = state_type.layout();
        if start_idx >= slots || slots - start_idx < count {
            return Err(InvalidCaptureRange);
        }

        for idx in start_idx..start_idx + count {
            let byte = &mut self.0[offset + idx / 8];
            let bit = 1 << (idx % 8);
            if enabled {
                *byte |= bit;
            } else {
                *byte &= !bit;
            }
        }

        Ok(())
    }

    fn bit(&self, offset: usize, idx: usize) -> bool {
        self.0[offset + idx / 8] & (1 << (idx % 8)) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "d3d10.dll");
        assert_eq!(IMPORTS, "uuid d3d10core d3dcompiler_39 dxgi wined3d");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (29, 4, 7)
        );
    }

    #[test]
    fn bytewise_mask_algebra_matches_wine_reference() {
        let mut x = StateBlockMask::disabled();
        let mut y = StateBlockMask::disabled();
        x.enable_capture(StateType::VsSamplers, 0, 1).unwrap();
        x.enable_capture(StateType::Predication, 0, 1).unwrap();
        y.enable_capture(StateType::VsSamplers, 1, 1).unwrap();
        y.enable_capture(StateType::Predication, 0, 1).unwrap();

        let difference = x.difference(&y);
        assert_eq!(difference.as_bytes()[5], 0x03);
        assert_eq!(difference.as_bytes()[75], 0x00);

        let intersection = x.intersect(&y);
        assert_eq!(intersection.as_bytes()[5], 0x00);
        assert_eq!(intersection.as_bytes()[75], 0x01);

        let union = x.union(&y);
        assert_eq!(union.as_bytes()[5], 0x03);
        assert_eq!(union.as_bytes()[75], 0x01);
    }

    #[test]
    fn capture_ranges_match_wine_byte_boundary_cases() {
        let mut mask = StateBlockMask::enabled();
        mask.disable_capture(StateType::VsShaderResources, 8, 4)
            .unwrap();
        assert_eq!(&mask.as_bytes()[7..9], &[0xff, 0xf0]);

        let mut mask = StateBlockMask::disabled();
        mask.enable_capture(StateType::VsShaderResources, 9, 4)
            .unwrap();
        assert_eq!(&mask.as_bytes()[7..9], &[0x00, 0x1e]);

        let mut mask = StateBlockMask::enabled();
        mask.disable_capture(StateType::VsShaderResources, 8, 12)
            .unwrap();
        assert_eq!(&mask.as_bytes()[7..10], &[0xff, 0x00, 0xf0]);

        let mut mask = StateBlockMask::disabled();
        mask.enable_capture(StateType::VsShaderResources, 13, 12)
            .unwrap();
        assert_eq!(&mask.as_bytes()[8..11], &[0xe0, 0xff, 0x01]);
    }

    #[test]
    fn ranges_validate_without_mutating_on_error() {
        let mut mask = StateBlockMask::enabled();
        let original = mask;

        assert_eq!(
            mask.disable_capture(StateType::Vs, 0, 4),
            Err(InvalidCaptureRange)
        );
        assert_eq!(mask, original);
        assert_eq!(
            mask.enable_capture(StateType::Vs, 1, 1),
            Err(InvalidCaptureRange)
        );
        assert_eq!(mask, original);
        assert_eq!(
            mask.enable_capture(StateType::VsShaderResources, 128, 0),
            Err(InvalidCaptureRange)
        );
        assert_eq!(mask, original);
        assert_eq!(
            mask.enable_capture(StateType::PsConstantBuffers, usize::MAX, 1),
            Err(InvalidCaptureRange)
        );
        assert_eq!(mask, original);

        assert_eq!(
            mask.disable_capture(StateType::VsShaderResources, 4, 0),
            Ok(())
        );
        assert_eq!(mask, original);
    }

    #[test]
    fn get_setting_uses_lsb_first_and_rejects_out_of_range_slots() {
        let mut mask = StateBlockMask::disabled();
        mask.enable_capture(StateType::Vs, 0, 1).unwrap();
        mask.enable_capture(StateType::VsShaderResources, 3, 1)
            .unwrap();
        mask.enable_capture(StateType::VsShaderResources, 8, 1)
            .unwrap();

        assert!(mask.get_setting(StateType::Vs, 0));
        assert!(!mask.get_setting(StateType::Vs, 1));
        assert!(mask.get_setting(StateType::VsShaderResources, 3));
        assert!(mask.get_setting(StateType::VsShaderResources, 8));
        assert!(!mask.get_setting(StateType::VsShaderResources, 128));
        assert!(!mask.get_setting(StateType::Predication, 1));
    }

    #[test]
    fn enable_and_disable_all_follow_wine_full_byte_behavior() {
        let mut mask = StateBlockMask::disabled();
        mask.enable_all();
        assert!(mask.as_bytes().iter().all(|byte| *byte == 0xff));
        mask.disable_all();
        assert!(mask.as_bytes().iter().all(|byte| *byte == 0));
    }
}
