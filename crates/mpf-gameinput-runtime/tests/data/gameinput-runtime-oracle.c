/* Independent Wine 11.22 gameinput ABI probe; no gameinput import library. */
#include <windows.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define COUNT(a) (sizeof(a) / sizeof((a)[0]))
typedef HRESULT (WINAPI *create_fn)(void *);
typedef HRESULT (WINAPI *unload_fn)(void);
typedef HRESULT (WINAPI *class_fn)(void *, void *, void *);

#ifndef _WIN64
/* Use an EBP anchored frame so even a cdecl callee with the wrong stack pop can
 * be measured and recovered. The negative control is a real cdecl function. */
struct call_frame { FARPROC fn; void *arg[3]; unsigned count; LONG result, delta; };
void __cdecl stack_call(struct call_frame *frame);
__asm__(
    ".text\n.globl _stack_call\n.def _stack_call; .scl 2; .type 32; .endef\n"
    "_stack_call:\n push %ebp\n mov %esp,%ebp\n push %ebx\n push %esi\n push %edi\n sub $4,%esp\n"
    "mov 8(%ebp),%edx\n cmpl $3,16(%edx)\n jb 1f\n push 12(%edx)\n"
    "1: cmpl $2,16(%edx)\n jb 2f\n push 8(%edx)\n"
    "2: cmpl $1,16(%edx)\n jb 3f\n push 4(%edx)\n"
    "3: call *(%edx)\n"
    "mov 8(%ebp),%edx\n mov %eax,20(%edx)\n lea -16(%ebp),%ecx\n sub %esp,%ecx\n mov %ecx,24(%edx)\n"
    "lea -12(%ebp),%esp\n pop %edi\n pop %esi\n pop %ebx\n pop %ebp\n ret\n");
static HRESULT __cdecl wrong_pop(void *a, void *b, void *c)
{ (void)a; (void)b; (void)c; return 0; }
static HRESULT __cdecl wrong_pop_one(void *a)
{ (void)a; return 0; }
#endif

static void die(const char *message)
{
    fprintf(stderr, "probe failure: %s last-error=%lu\n", message, (unsigned long)GetLastError());
    ExitProcess(90);
}

/* The builtin PE entry includes CRT attach/detach processing, unlike its
 * unexported DllMain. Each synthetic call runs once in a disposable process;
 * the baseline's genuine loader lifecycle is never re-entered. */
static unsigned disable_calls;
static HMODULE disable_module;
static BOOL disable_result;

static BOOL WINAPI record_disable(HMODULE module)
{
    ++disable_calls;
    disable_module = module;
    return disable_result;
}

static void *image_rva(HMODULE module, SIZE_T image_size, SIZE_T rva, SIZE_T length)
{
    if (!rva || rva >= image_size || length > image_size - rva) die("RVA outside image");
    return (unsigned char *)module + rva;
}

static const char *image_string(HMODULE module, SIZE_T image_size, SIZE_T rva)
{
    const char *s = image_rva(module, image_size, rva, 1);
    if (!memchr(s, 0, image_size - rva)) die("unterminated image string");
    return s;
}

static ULONG_PTR *disable_slot(HMODULE module, const IMAGE_NT_HEADERS *nt)
{
    SIZE_T size = nt->OptionalHeader.SizeOfImage, i;
    IMAGE_DATA_DIRECTORY dir = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT];
    IMAGE_IMPORT_DESCRIPTOR *imports = image_rva(module, size, dir.VirtualAddress, dir.Size);
    ULONG_PTR *found = NULL;
    int terminated = 0;
    if (dir.Size < sizeof(*imports)) die("missing import directory");
    for (i = 0; i < dir.Size / sizeof(*imports); ++i) {
        IMAGE_IMPORT_DESCRIPTOR *imp = &imports[i];
        SIZE_T j;
        if (!imp->Name && !imp->FirstThunk && !imp->OriginalFirstThunk) { terminated = 1; break; }
        if (!imp->Name || !imp->FirstThunk || !imp->OriginalFirstThunk) die("missing import names/thunks");
        if (_stricmp(image_string(module, size, imp->Name), "kernel32.dll")) continue;
        for (j = 0; j < size / sizeof(IMAGE_THUNK_DATA); ++j) {
            SIZE_T offset = j * sizeof(IMAGE_THUNK_DATA);
            IMAGE_THUNK_DATA *name, *slot;
            SIZE_T name_rva;
            if (offset > size || imp->OriginalFirstThunk > size - offset || imp->FirstThunk > size - offset)
                die("import thunk offset outside image");
            name = image_rva(module, size, (SIZE_T)imp->OriginalFirstThunk + offset, sizeof(*name));
            slot = image_rva(module, size, (SIZE_T)imp->FirstThunk + offset, sizeof(*slot));
            if (!name->u1.AddressOfData) break;
            if (IMAGE_SNAP_BY_ORDINAL(name->u1.Ordinal)) continue;
            name_rva = (SIZE_T)name->u1.AddressOfData;
            image_rva(module, size, name_rva, sizeof(WORD) + 1);
            if (!strcmp(image_string(module, size, name_rva + sizeof(WORD)), "DisableThreadLibraryCalls")) {
                if (found || (uintptr_t)&slot->u1.Function % sizeof(ULONG_PTR)) die("ambiguous or unaligned IAT slot");
                found = &slot->u1.Function;
            }
        }
        if (j == size / sizeof(IMAGE_THUNK_DATA)) die("unterminated import thunks");
    }
    if (!terminated || !found || !*found) die("DisableThreadLibraryCalls IAT slot unavailable");
    return found;
}

static void write_slot(ULONG_PTR *slot, ULONG_PTR value)
{
    DWORD old, ignored;
    if (!VirtualProtect(slot, sizeof(*slot), PAGE_READWRITE, &old)) die("unprotect IAT");
    *slot = value;
    if (!VirtualProtect(slot, sizeof(*slot), old, &ignored)) die("restore IAT protection");
}

static void entry_case(const char *path, DWORD reason, BOOL hook_result, BOOL reserved_value)
{
    typedef BOOL (WINAPI *entry_fn)(HINSTANCE, DWORD, void *);
    HMODULE module = LoadLibraryA(path);
    IMAGE_DOS_HEADER *dos;
    IMAGE_NT_HEADERS *nt;
    IMAGE_SECTION_HEADER *sections;
    ULONG_PTR *slot, original, hook;
    MEMORY_BASIC_INFORMATION before, after;
    void *entry_address, *reserved = (void *)(uintptr_t)reserved_value;
    entry_fn entry;
    char actual[MAX_PATH];
    unsigned i;
    int executable = 0, control, module_ok, restored;
    LONG result, delta = 0;
    if (!module || !GetModuleFileNameA(module, actual, sizeof(actual))) die("entry load/path");
    fprintf(stderr, "loaded module: %s\n", actual);
    dos = (IMAGE_DOS_HEADER *)module;
    if (dos->e_magic != IMAGE_DOS_SIGNATURE || dos->e_lfanew <= 0 || dos->e_lfanew > 0x100000)
        die("entry DOS header");
    nt = (IMAGE_NT_HEADERS *)((unsigned char *)module + dos->e_lfanew);
    if (nt->Signature != IMAGE_NT_SIGNATURE || !nt->OptionalHeader.AddressOfEntryPoint ||
        nt->OptionalHeader.Magic != IMAGE_NT_OPTIONAL_HDR_MAGIC ||
        nt->OptionalHeader.NumberOfRvaAndSizes <= IMAGE_DIRECTORY_ENTRY_IMPORT)
        die("entry PE header");
    entry_address = image_rva(module, nt->OptionalHeader.SizeOfImage, nt->OptionalHeader.AddressOfEntryPoint, 1);
    sections = IMAGE_FIRST_SECTION(nt);
    if ((unsigned char *)sections < (unsigned char *)module ||
        (SIZE_T)((unsigned char *)sections - (unsigned char *)module) > nt->OptionalHeader.SizeOfImage ||
        nt->FileHeader.NumberOfSections > (nt->OptionalHeader.SizeOfImage -
            (SIZE_T)((unsigned char *)sections - (unsigned char *)module)) / sizeof(*sections))
        die("entry section table");
    for (i = 0; i < nt->FileHeader.NumberOfSections; ++i) {
        SIZE_T rva = nt->OptionalHeader.AddressOfEntryPoint, start = sections[i].VirtualAddress;
        if (rva >= start && rva - start < sections[i].Misc.VirtualSize &&
            (sections[i].Characteristics & IMAGE_SCN_MEM_EXECUTE)) ++executable;
    }
    if (executable != 1 || GetProcAddress(module, "DllMain")) die("entry section/export");
    slot = disable_slot(module, nt);
    original = *slot;
    if (original != (ULONG_PTR)GetProcAddress(GetModuleHandleA("kernel32.dll"), "DisableThreadLibraryCalls"))
        die("IAT slot is not resolved DisableThreadLibraryCalls");
    if (VirtualQuery(slot, &before, sizeof(before)) != sizeof(before)) die("query IAT protection");
    disable_calls = 0; disable_module = NULL; disable_result = hook_result;
    control = record_disable(module) == hook_result && disable_calls == 1 && disable_module == module;
    disable_calls = 0; disable_module = (HMODULE)(uintptr_t)1;
    hook = (ULONG_PTR)record_disable;
    write_slot(slot, hook);
    if (*slot != hook) die("IAT hook not installed");
#ifdef _WIN64
    memcpy(&entry, &entry_address, sizeof(entry));
    result = entry(module, reason, reserved);
#else
    {
        struct call_frame c = {0};
        memcpy(&c.fn, &entry_address, sizeof(c.fn));
        c.arg[0] = module; c.arg[1] = (void *)(uintptr_t)reason; c.arg[2] = reserved;
        c.count = 3; stack_call(&c); result = c.result; delta = c.delta;
    }
    (void)entry;
#endif
    write_slot(slot, original);
    restored = *slot == original && VirtualQuery(slot, &after, sizeof(after)) == sizeof(after) &&
        before.Protect == after.Protect;
    module_ok = reason == DLL_PROCESS_ATTACH ? disable_module == module : disable_module == (HMODULE)(uintptr_t)1;
    printf("entry reason=%08lx hook=%d reserved=%d result=%ld calls=%u module=%d stack=%ld control=%d restored=%d\n",
           (unsigned long)reason, hook_result, reserved_value, (long)result, disable_calls,
           module_ok, (long)delta, control, restored);
    fflush(NULL);
    /* Do not unload or run process-detach a second time after synthetic CRT
     * attach/detach. The separate baseline process performs normal lifecycle. */
    TerminateProcess(GetCurrentProcess(), 0);
    for (;;) { }
}

#include "probe-body.inc"
