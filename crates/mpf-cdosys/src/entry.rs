/// `DllMain` from `libs/winecrt0/dll_main.c`, which cdosys uses because `main.c`
/// defines none. It returns `TRUE` for every reason. Its attach-time call to
/// `DisableThreadLibraryCalls` is an OS side effect and is not modelled.
pub fn dll_main(_reason: u32) -> bool {
    true
}
