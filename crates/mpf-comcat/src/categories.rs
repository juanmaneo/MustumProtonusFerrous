/// Returns whether a class satisfies the requested implemented and required categories.
///
/// Every category in `requested_implemented` must appear in `class_implemented`, and every
/// category in `class_required` must appear in `requested_required`. Category names are compared
/// using ASCII case-insensitive matching, corresponding to Wine's `wcsicmp` over GUID strings.
/// Extra class implementation categories and extra requested required categories are allowed.
///
/// # Examples
///
/// ```
/// use mpf_comcat::matches_categories;
///
/// assert!(matches_categories(&["{CAT-A}"], &[], &["{cat-a}"], &[]));
/// ```
#[must_use]
pub fn matches_categories(
    class_implemented: &[&str],
    class_required: &[&str],
    requested_implemented: &[&str],
    requested_required: &[&str],
) -> bool {
    requested_implemented.iter().all(|requested| {
        class_implemented
            .iter()
            .any(|class| class.eq_ignore_ascii_case(requested))
    }) && class_required.iter().all(|required| {
        requested_required
            .iter()
            .any(|requested| requested.eq_ignore_ascii_case(required))
    })
}
