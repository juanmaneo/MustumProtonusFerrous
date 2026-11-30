//! Parsing of `comm.drv16.spec` lines.
//!
//! winebuild reads the spec line by line: a line whose first non-space character is `#` is a
//! comment and skipped entirely (that is why `#16 stub WEP` is not an export), and a `#` starts
//! a trailing comment on an export line (`17 stub SUSPENDOPENCOMMPORTS # win3.1`). What remains
//! of an export line is `<ordinal> stub <NAME>`.

/// Parses one line of `comm.drv16.spec`.
///
/// Returns `Some` for an active stub export line, `None` for comments, blank lines, and anything
/// that is not exactly `<ordinal> stub <NAME>` (after comment stripping). The name is borrowed
/// from `line`.
pub fn parse_stub_export(line: &str) -> Option<(u16, &str)> {
    let without_comment = line.split('#').next()?.trim();
    if without_comment.is_empty() {
        return None;
    }
    let mut fields = without_comment.split_whitespace();
    let ordinal = fields.next()?.parse().ok()?;
    if fields.next()? != "stub" {
        return None;
    }
    let name = fields.next()?;
    if fields.next().is_some() {
        return None;
    }
    Some((ordinal, name))
}

/// Parses every active stub export of a spec file's contents, in file order.
pub fn parse_spec(contents: &str) -> Vec<(u16, &str)> {
    contents.lines().filter_map(parse_stub_export).collect()
}
