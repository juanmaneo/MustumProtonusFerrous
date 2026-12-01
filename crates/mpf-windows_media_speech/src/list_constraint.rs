//! `listconstraint.c`: copied commands and an initially disabled constraint.
use crate::vector::{Item, Vector};
use crate::{HResult, E_NOTIMPL, E_POINTER};

#[derive(Debug)]
pub struct ListConstraint {
    commands: Vector<String>,
    enabled: bool,
}
impl ListConstraint {
    pub fn create(commands: Option<&[Item<String>]>) -> Result<Self, HResult> {
        Self::create_with_tag(commands, None)
    }
    pub fn create_with_tag(
        commands: Option<&[Item<String>]>,
        _tag: Option<&str>,
    ) -> Result<Self, HResult> {
        let commands = commands.ok_or(E_POINTER)?;
        Ok(Self {
            commands: Vector::from_items(commands.iter().cloned()),
            enabled: false,
        })
    }
    pub fn commands(&self) -> Vector<String> {
        self.commands.clone()
    }
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
    pub fn tag(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn set_tag(&mut self, _tag: &str) -> HResult {
        E_NOTIMPL
    }
    pub fn constraint_type(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn probability(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn set_probability(&mut self, _value: i32) -> HResult {
        E_NOTIMPL
    }
    pub fn activate_instance() -> HResult {
        E_NOTIMPL
    }
}
