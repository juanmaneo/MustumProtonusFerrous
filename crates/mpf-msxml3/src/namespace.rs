//! Pure namespace context operations from `mxnamespace.c`.
use crate::{HResult, E_FAIL, E_INVALIDARG, E_NOTIMPL, S_FALSE, S_OK};

pub const XML_URI: &str = "http://www.w3.org/XML/1998/namespace";
/// From `include/msxml2.idl` (`E_XML_BUFFERTOOSMALL`).
pub const E_XML_BUFFERTOOSMALL: HResult = 0xc00c_e226;

#[derive(Debug, Clone)]
pub struct NamespaceManager {
    // Last context is the head of the C linked list; entries retain declaration order.
    contexts: Vec<Vec<(String, Option<String>)>>,
    allow_override: bool,
}

impl Default for NamespaceManager {
    fn default() -> Self {
        Self {
            contexts: vec![Self::context()],
            allow_override: true,
        }
    }
}

impl NamespaceManager {
    fn context() -> Vec<(String, Option<String>)> {
        vec![("xml".into(), Some(XML_URI.into()))]
    }

    pub fn allow_override(&self) -> bool {
        self.allow_override
    }
    pub fn set_allow_override(&mut self, value: bool) {
        self.allow_override = value;
    }
    pub fn push_context(&mut self) {
        self.contexts.push(Self::context());
    }
    pub fn pop_context(&mut self) -> HResult {
        if self.contexts.len() == 1 {
            E_FAIL
        } else {
            self.contexts.pop();
            S_OK
        }
    }

    /// NULL prefix denotes the empty prefix. NULL URI is accepted only for a NULL prefix.
    pub fn declare_prefix(&mut self, prefix: Option<&str>, uri: Option<&str>) -> HResult {
        if prefix.is_some_and(|p| p == "xml" || p == "xmlns" || uri.is_none()) {
            return E_INVALIDARG;
        }
        let prefix = prefix.unwrap_or("");
        let top = self.contexts.len() - 1;
        let context = &mut self.contexts[top];
        if let Some((_, existing)) = context.iter_mut().find(|(p, _)| p == prefix) {
            if !self.allow_override {
                return E_FAIL;
            }
            *existing = uri.map(str::to_owned);
            S_FALSE
        } else {
            context.push((prefix.into(), uri.map(str::to_owned)));
            S_OK
        }
    }

    /// Index zero is `xml`; remaining entries are returned in reverse insertion order.
    pub fn declared_prefix(&self, index: i32) -> Result<&str, HResult> {
        let context = &self.contexts[self.contexts.len() - 1];
        let index = usize::try_from(index).map_err(|_| E_FAIL)?;
        if index >= context.len() {
            return Err(E_FAIL);
        }
        let pos = if index == 0 { 0 } else { context.len() - index };
        Ok(&context[pos].0)
    }

    /// C's `prefix_len` is a UTF-16 unit count. A missing buffer requests only the length.
    pub fn declared_prefix_buffer(
        &self,
        index: i32,
        capacity: Option<usize>,
    ) -> Result<(&str, usize), HResult> {
        let prefix = self.declared_prefix(index)?;
        let len = prefix.encode_utf16().count();
        if capacity.is_some_and(|n| n < len) {
            return Err(E_XML_BUFFERTOOSMALL);
        }
        Ok((prefix, len))
    }

    /// Searches the newest context first; `index` other than zero is unsupported by Wine.
    pub fn prefix(&self, uri: Option<&str>, index: i32) -> Result<&str, HResult> {
        let uri = uri.filter(|s| !s.is_empty()).ok_or(E_INVALIDARG)?;
        for context in self.contexts.iter().rev() {
            for (prefix, value) in context {
                if value.as_deref() == Some(uri) {
                    return if index == 0 { Ok(prefix) } else { Err(E_FAIL) };
                }
            }
        }
        Err(E_FAIL)
    }

    pub fn prefix_buffer(
        &self,
        uri: Option<&str>,
        index: i32,
        capacity: Option<usize>,
    ) -> Result<(&str, usize), HResult> {
        let prefix = self.prefix(uri, index)?;
        let len = prefix.encode_utf16().count();
        if capacity.is_some_and(|n| n < len) {
            return Err(E_XML_BUFFERTOOSMALL);
        }
        Ok((prefix, len))
    }

    /// Only the current context is searched. An unknown prefix returns `S_FALSE` in C.
    pub fn uri(&self, prefix: Option<&str>, from_node: bool) -> Result<Option<&str>, HResult> {
        let prefix = prefix.ok_or(E_INVALIDARG)?;
        if from_node {
            return Err(E_NOTIMPL);
        }
        Ok(self.contexts[self.contexts.len() - 1]
            .iter()
            .find(|(p, _)| p == prefix)
            .map(|(_, uri)| uri.as_deref().unwrap_or("")))
    }

    /// HRESULT-shaped `getURI` lookup; an undefined prefix has `S_FALSE` status.
    pub fn uri_hr(&self, prefix: Option<&str>, from_node: bool) -> (HResult, Option<&str>) {
        match self.uri(prefix, from_node) {
            Ok(Some(uri)) => (S_OK, Some(uri)),
            Ok(None) => (S_FALSE, None),
            Err(hr) => (hr, None),
        }
    }

    pub fn uri_buffer(
        &self,
        prefix: Option<&str>,
        from_node: bool,
        capacity: Option<usize>,
    ) -> Result<(Option<&str>, usize), HResult> {
        let uri = self.uri(prefix, from_node)?;
        let len = uri.unwrap_or("").encode_utf16().count();
        if uri.is_some() && capacity.is_some_and(|n| n < len) {
            return Err(E_XML_BUFFERTOOSMALL);
        }
        Ok((uri, len))
    }
}
