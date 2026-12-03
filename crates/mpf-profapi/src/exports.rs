/// The decimal ordinal identifiers in `profapi.spec`, in spec order. These are not export names.
pub const EXPORTS: [&str; 17] = [
    "101", "102", "103", "104", "105", "106", "107", "108", "109", "110", "111", "112", "113",
    "114", "115", "116", "117",
];

/// Whether `dlls/profapi/profapi.spec` exports `name` by name.
/// All entries are unnamed, so no name resolves.
pub fn is_export(_name: &str) -> bool {
    false
}
