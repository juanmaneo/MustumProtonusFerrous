//! `IMXAttributes`/`ISAXAttributes` storage from `mxwriter.c`.
use crate::mxwriter::Version;
use crate::{HResult, E_INVALIDARG, E_POINTER, S_OK};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MxAttribute {
    pub uri: String,
    pub local: String,
    pub qname: String,
    pub type_: String,
    pub value: String,
}

#[derive(Debug, Clone, Default)]
pub struct MxAttributes {
    class_version: Version,
    attrs: Vec<MxAttribute>,
}

impl MxAttributes {
    pub fn new(class_version: Version) -> Self {
        Self {
            class_version,
            attrs: Vec::new(),
        }
    }

    fn strict_pointers(&self) -> bool {
        matches!(self.class_version, Version::Default | Version::Msxml3)
    }

    /// MSXML6 accepts NULL strings; older versions reject them. A NULL type becomes `""`.
    pub fn add_attribute(
        &mut self,
        uri: Option<&str>,
        local: Option<&str>,
        qname: Option<&str>,
        type_: Option<&str>,
        value: Option<&str>,
    ) -> HResult {
        let all = [uri, local, qname, type_, value];
        if all.iter().any(Option::is_none) && self.class_version != Version::Msxml6 {
            return E_INVALIDARG;
        }
        let own = |s: Option<&str>| s.unwrap_or("").to_owned();
        self.attrs.push(MxAttribute {
            uri: own(uri),
            local: own(local),
            qname: own(qname),
            type_: own(type_),
            value: own(value),
        });
        S_OK
    }

    pub fn clear(&mut self) {
        self.attrs.clear();
    }
    pub fn len(&self) -> usize {
        self.attrs.len()
    }
    pub fn is_empty(&self) -> bool {
        self.attrs.is_empty()
    }

    fn slot(&mut self, index: i32) -> Result<&mut MxAttribute, HResult> {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.attrs.get_mut(i))
            .ok_or(E_INVALIDARG)
    }

    pub fn remove_attribute(&mut self, index: i32) -> HResult {
        match usize::try_from(index) {
            Ok(i) if i < self.attrs.len() => {
                self.attrs.remove(i);
                S_OK
            }
            _ => E_INVALIDARG,
        }
    }
    pub fn set_local_name(&mut self, index: i32, local: &str) -> HResult {
        self.slot(index).map_or(E_INVALIDARG, |a| {
            a.local = local.into();
            S_OK
        })
    }
    pub fn set_qname(&mut self, index: i32, qname: &str) -> HResult {
        self.slot(index).map_or(E_INVALIDARG, |a| {
            a.qname = qname.into();
            S_OK
        })
    }
    pub fn set_uri(&mut self, index: i32, uri: &str) -> HResult {
        self.slot(index).map_or(E_INVALIDARG, |a| {
            a.uri = uri.into();
            S_OK
        })
    }
    pub fn set_value(&mut self, index: i32, value: &str) -> HResult {
        self.slot(index).map_or(E_INVALIDARG, |a| {
            a.value = value.into();
            S_OK
        })
    }

    /// `getLength`; a missing out pointer is safely rejected on every version.
    pub fn length_hr(&self, has_out: bool) -> Result<usize, HResult> {
        if !has_out {
            return Err(E_POINTER);
        }
        Ok(self.attrs.len())
    }

    pub fn get(&self, index: i32) -> Result<&MxAttribute, HResult> {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.attrs.get(i))
            .ok_or(E_INVALIDARG)
    }

    /// `getType`/`getValue`, with safe rejection of missing out pointers.
    pub fn type_hr(&self, index: i32, has_out: bool) -> Result<&str, HResult> {
        let attr = self.get(index)?;
        if !has_out {
            return Err(E_POINTER);
        }
        Ok(&attr.type_)
    }
    pub fn value_hr(&self, index: i32, has_out: bool) -> Result<&str, HResult> {
        let attr = self.get(index)?;
        if !has_out {
            return Err(E_POINTER);
        }
        Ok(&attr.value)
    }

    pub fn index_from_name(
        &self,
        uri: Option<&str>,
        local: Option<&str>,
        has_out: bool,
    ) -> Result<usize, HResult> {
        if !has_out && self.strict_pointers() {
            return Err(E_POINTER);
        }
        let (Some(uri), Some(local), true) = (uri, local, has_out) else {
            return Err(E_INVALIDARG);
        };
        self.attrs
            .iter()
            .position(|a| a.uri == uri && a.local == local)
            .ok_or(E_INVALIDARG)
    }
    /// An empty qname never matches (`!len` is rejected before the search).
    pub fn index_from_qname(&self, qname: Option<&str>, has_out: bool) -> Result<usize, HResult> {
        if !has_out && self.strict_pointers() {
            return Err(E_POINTER);
        }
        let (Some(qname), true) = (qname, has_out) else {
            return Err(E_INVALIDARG);
        };
        if qname.is_empty() {
            return Err(E_INVALIDARG);
        }
        self.attrs
            .iter()
            .position(|a| a.qname == qname)
            .ok_or(E_INVALIDARG)
    }

    fn null_arg_error(&self) -> HResult {
        if self.strict_pointers() {
            E_POINTER
        } else {
            E_INVALIDARG
        }
    }
    pub fn value_from_name(
        &self,
        uri: Option<&str>,
        local: Option<&str>,
        has_out: bool,
    ) -> Result<&str, HResult> {
        if uri.is_none() || local.is_none() || !has_out {
            return Err(self.null_arg_error());
        }
        let index = self.index_from_name(uri, local, true)?;
        Ok(&self.attrs[index].value)
    }
    pub fn value_from_qname(&self, qname: Option<&str>, has_out: bool) -> Result<&str, HResult> {
        if qname.is_none() || !has_out {
            return Err(self.null_arg_error());
        }
        let index = self.index_from_qname(qname, true)?;
        Ok(&self.attrs[index].value)
    }
}
