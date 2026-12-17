/* Actual caller-side SEH, not VEH/ExitProcess or longjmp. Compile with Clang's
 * Windows GNU headers and -fms-extensions, then link with matching MinGW GCC.
 * Every __except returns normally to its caller, in one reusable process.
 * Adapted from acledit-unwind-oracle.c. Independent reference: Wine 11.22,
 * commit 9f8c4ae4d35c7ff4153267aba9618c026f5f5583,
 * dlls/wmilib.sys/{main.c,wmilib.sys.spec,Makefile.in}, libs/winecrt0/stub.c,
 * and dlls/ntdll/loader.c (alloc_module/is_dll_native_subsystem).
 *
 * Usage: probe.exe ABSOLUTE-WINDOWS-PATH. No implementation headers, import
 * library or source file are used. Successful stderr contains the resolved
 * module path and Wine's 31 x64 / 62 WoW64 stub diagnostics. The Rust harness
 * checks every message and caller offset, normalizing only absolute PCs.
 * Stdout has no addresses or PE alignment values.
 * There is no VEH, exception continuation or exception-driven process exit:
 * ExitProcess below is only a failing assertion/unhandled-exception fallback.
 *
 * Clang 23.1.5: x86_64-w64-windows-gnu works directly. Its i686 GNU backend
 * leaves SEH table labels undefined, even for a minimal __try/__except. The
 * tested i686 workaround preprocesses with i686-w64-windows-gnu, then compiles
 * that .i file with i686-pc-windows-msvc (same Win32 C/stdcall ABI). Before the
 * MinGW link, objcopy --remove-section=.sxdata discards optional MS SafeSEH
 * linker metadata, which GNU ld otherwise places below the image base. Import
 * only _except_handler3 from msvcrt.dll via a tiny dlltool library, rather than
 * UCRT's private API set. All other CRT imports remain MinGW's normal defaults.
 * No SEH registration, scope table, unwind code or native DLL is patched.
 */
#include <windows.h>
#include <winternl.h>
#include <excpt.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#define STUB_CODE ((DWORD)0x80000100)
#define ARRAY_COUNT(a) (sizeof(a) / sizeof((a)[0]))
#define NOINLINE __declspec(noinline)
#ifdef _WIN64
#define READ_SP(value) __asm__ __volatile__("mov %%rsp, %0" : "=r"(value))
#else
#define READ_SP(value) __asm__ __volatile__("mov %%esp, %0" : "=r"(value))
#endif

/* Unknown signatures: no argument is read by a Wine stub, and it never returns.
 * In particular there is no invented i686 stdcall argument count/stack pop. */
typedef void (WINAPI *stub_function)(void);
typedef VOID (WINAPI *raise_function)(DWORD, DWORD, DWORD, const ULONG_PTR *);
typedef NTSTATUS (WINAPI *entry_function)(void *, void *);

struct stub_row { WORD ordinal; const char *name; };
static const struct stub_row stubs[] = {
    {1, "DllInitialize"}, {2, "DllUnload"}, {3, "WmiCompleteRequest"},
    {4, "WmiFireEvent"}, {5, "WmiSystemControl"}
};

struct observation {
    const char *expected;
    DWORD code, flags, parameters;
    ULONG_PTR information[2];
    unsigned int filters, caught, finally_calls, abnormal, continued;
    unsigned int inner_guards, stub_returned, inner_returned;
};

/* The filter uses process-owned state, not a captured parent-frame local: an
 * invalid DLL unwind table must produce a useful failure, not corrupt the
 * diagnostic's own expected-name pointer during exception search. */
static struct observation *active_observation;
static raise_function real_raise;
static unsigned int raise_calls;
static ULONG_PTR first_information[2];
static const ULONG_PTR *first_arguments;
static const char *retry_function;

static void fatal(const char *message)
{
    fprintf(stderr, "wmilib failure: %s (last-error=%lu)\n", message, (unsigned long)GetLastError());
    fflush(NULL);
    ExitProcess(91);
}

static LONG WINAPI unhandled(EXCEPTION_POINTERS *pointers)
{
    fprintf(stderr, "unwind unhandled: code=%08lx flags=%08lx\n",
            (unsigned long)pointers->ExceptionRecord->ExceptionCode,
            (unsigned long)pointers->ExceptionRecord->ExceptionFlags);
    fatal("caller SEH did not catch the exception");
    return EXCEPTION_EXECUTE_HANDLER;
}

static int string_equals(ULONG_PTR address, const char *expected)
{
    SIZE_T i, length = strlen(expected) + 1;
    if (!address || length > 96) return 0;
    for (i = 0; i < length; ++i)
    {
        char value;
        SIZE_T copied = 0;
        if (address > UINTPTR_MAX - i ||
            !ReadProcessMemory(GetCurrentProcess(), (const void *)(address + i), &value, 1, &copied) ||
            copied != 1 || value != expected[i]) return 0;
    }
    return 1;
}

static void check_payload(DWORD code, DWORD flags, DWORD count,
                          const ULONG_PTR *information, const char *expected, const char *phase)
{
    ULONG_PTR saved[2] = {0, 0};
    SIZE_T copied = 0;
    int readable = count == 2 && information &&
        ReadProcessMemory(GetCurrentProcess(), information, saved, sizeof(saved), &copied) &&
        copied == sizeof(saved);
    int module_ok = readable && string_equals(saved[0], "wmilib.sys");
    int function_ok = readable && string_equals(saved[1], expected);
    if (code != STUB_CODE || flags != EXCEPTION_NONCONTINUABLE || count != 2 || !module_ok || !function_ok)
    {
        fprintf(stderr, "unwind payload: phase=%s expected=%s code=%08lx flags=%08lx parameters=%lu module=%d function=%d\n",
                phase, expected, (unsigned long)code, (unsigned long)flags,
                (unsigned long)count, module_ok, function_ok);
        fatal("incorrect exception code/flags/parameters/string pointers");
    }
}

static LONG catch_filter(EXCEPTION_POINTERS *pointers)
{
    struct observation *observation = active_observation;
    EXCEPTION_RECORD *record = pointers->ExceptionRecord;
    check_payload(record->ExceptionCode, record->ExceptionFlags, record->NumberParameters,
                  record->ExceptionInformation, observation->expected, "filter");
    if (++observation->filters != 1) fatal("duplicate caller filter");
    observation->code = record->ExceptionCode;
    observation->flags = record->ExceptionFlags;
    observation->parameters = record->NumberParameters;
    memcpy(observation->information, record->ExceptionInformation, sizeof(observation->information));
    return EXCEPTION_EXECUTE_HANDLER;
}

static NOINLINE void invoke_frame(stub_function function, struct observation *observation)
{
    volatile ULONG_PTR guards[4] = {0x13579bdfu, UINTPTR_MAX, 0x2468ace0u, 0};
    __try
    {
        function();
        observation->stub_returned = 1;
    }
    __finally
    {
        ++observation->finally_calls;
        observation->abnormal = AbnormalTermination() != 0;
        observation->inner_guards = guards[0] == 0x13579bdfu && guards[1] == UINTPTR_MAX &&
                                    guards[2] == 0x2468ace0u && guards[3] == 0;
    }
    observation->inner_returned = 1;
}

static NOINLINE void clobber_stack(void)
{
    volatile unsigned char bytes[2048];
    SIZE_T i;
    for (i = 0; i < sizeof(bytes); ++i) bytes[i] = (unsigned char)(i ^ 0xa5u);
}

static void check_persistent(const struct observation *observation)
{
    check_payload(observation->code, observation->flags, observation->parameters,
                  observation->information, observation->expected, "persistent");
}

static NOINLINE void catch_call(stub_function function, struct observation *observation,
                                entry_function entry)
{
    volatile ULONG_PTR guards[4] = {UINTPTR_MAX, 0x0badf00du, 0, 0x55aa55aau};
    /* Keep the saved SP in memory across the SEH landing pad, independent of
     * the compiler's nonvolatile-register allocation for __except locals. */
    volatile ULONG_PTR before, after;
    HANDLE event;
    active_observation = observation;
    READ_SP(before);
    __try
    {
        invoke_frame(function, observation);
        fatal("stub returned instead of raising");
    }
    __except(catch_filter(GetExceptionInformation()))
    {
        ++observation->caught;
    }
    /* Execution reaches here via the Windows SEH unwinder. Check both frames,
     * then overwrite retired stack frames before rereading the saved strings. */
    READ_SP(after);
    ++observation->continued;
    if (before != after || guards[0] != UINTPTR_MAX || guards[1] != 0x0badf00du ||
        guards[2] != 0 || guards[3] != 0x55aa55aau || observation->filters != 1 ||
        observation->caught != 1 || observation->continued != 1 ||
        observation->finally_calls != 1 || !observation->abnormal ||
        !observation->inner_guards || observation->stub_returned || observation->inner_returned)
    {
        fprintf(stderr, "unwind state: expected=%s stack=%d outer_guards=%d observation=%d filters=%u caught=%u finally=%u abnormal=%u inner_guards=%u stub_returned=%u inner_returned=%u continued=%u\n",
                active_observation->expected, before == after,
                guards[0] == UINTPTR_MAX && guards[1] == 0x0badf00du && guards[2] == 0 && guards[3] == 0x55aa55aau,
                observation == active_observation, active_observation->filters, active_observation->caught,
                active_observation->finally_calls, active_observation->abnormal, active_observation->inner_guards,
                active_observation->stub_returned, active_observation->inner_returned, active_observation->continued);
        fatal("SEH failed to unwind, run finally, restore stack or preserve guards");
    }
    clobber_stack();
    check_persistent(observation);
    if (entry((void *)(UINT_PTR)UINTPTR_MAX, (void *)(UINT_PTR)INTPTR_MIN) != 0)
        fatal("driver entry unusable after unwind");
    event = CreateEventA(NULL, TRUE, FALSE, NULL);
    if (!event || !SetEvent(event) || WaitForSingleObject(event, 0) != WAIT_OBJECT_0 || !CloseHandle(event))
        fatal("process unusable after unwind");
}

static NOINLINE void WINAPI local_control(void)
{
    ULONG_PTR information[2] = {(ULONG_PTR)"wmilib.sys", (ULONG_PTR)"positive-control"};
    RaiseException(STUB_CODE, EXCEPTION_NONCONTINUABLE, 2, information);
    fatal("local RaiseException returned");
}

/* This is a known OS ABI, not a guessed stub signature. Returning twice tests
 * the source's for (;;) RaiseException(...) retry loop without ever resuming a
 * raised noncontinuable exception. Only the third call raises a real exception. */
static NOINLINE VOID WINAPI retry_raise(DWORD code, DWORD flags, DWORD count,
                                        const ULONG_PTR *information)
{
    check_payload(code, flags, count, information, retry_function, "retry");
    ++raise_calls;
    if (raise_calls == 1)
    {
        first_arguments = information;
        memcpy(first_information, information, sizeof(first_information));
    }
    if (first_arguments != information || memcmp(first_information, information, sizeof(first_information)))
        fatal("retry changed argument array or string pointers");
    if (raise_calls <= 2) return;
    if (raise_calls != 3) fatal("unexpected RaiseException retry count");
    real_raise(code, flags, count, information);
    fatal("delegated RaiseException returned");
}

static IMAGE_NT_HEADERS *image_headers(HMODULE module)
{
    BYTE *base = (BYTE *)module;
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS copy, *nt;
    SIZE_T copied = 0;
    if (!ReadProcessMemory(GetCurrentProcess(), base, &dos, sizeof(dos), &copied) ||
        copied != sizeof(dos) || dos.e_magic != IMAGE_DOS_SIGNATURE ||
        dos.e_lfanew < (LONG)sizeof(dos) || dos.e_lfanew > 0x100000)
        fatal("invalid loaded DOS header");
    nt = (IMAGE_NT_HEADERS *)(base + dos.e_lfanew);
    if (!ReadProcessMemory(GetCurrentProcess(), nt, &copy, sizeof(copy), &copied) ||
        copied != sizeof(copy) || copy.Signature != IMAGE_NT_SIGNATURE ||
        copy.FileHeader.SizeOfOptionalHeader != sizeof(copy.OptionalHeader) ||
        !copy.FileHeader.NumberOfSections || copy.FileHeader.NumberOfSections > 32 ||
        copy.OptionalHeader.NumberOfRvaAndSizes != IMAGE_NUMBEROF_DIRECTORY_ENTRIES ||
        copy.OptionalHeader.SizeOfImage < sizeof(copy) || copy.OptionalHeader.SizeOfImage > 0x4000000 ||
        (DWORD)dos.e_lfanew > copy.OptionalHeader.SizeOfImage - sizeof(copy))
        fatal("invalid loaded PE header");
#ifdef _WIN64
    if (copy.FileHeader.Machine != IMAGE_FILE_MACHINE_AMD64 ||
        copy.OptionalHeader.Magic != IMAGE_NT_OPTIONAL_HDR64_MAGIC)
#else
    if (copy.FileHeader.Machine != IMAGE_FILE_MACHINE_I386 ||
        copy.OptionalHeader.Magic != IMAGE_NT_OPTIONAL_HDR32_MAGIC)
#endif
        fatal("image architecture does not match caller");
    return nt;
}

static void *image_rva(HMODULE module, ULONG_PTR rva, SIZE_T bytes)
{
    DWORD size = image_headers(module)->OptionalHeader.SizeOfImage;
    if (!rva || rva >= size || bytes > size - rva) fatal("RVA outside loaded image");
    return (BYTE *)module + rva;
}

static void image_text(HMODULE module, DWORD rva, char text[96])
{
    DWORD size = image_headers(module)->OptionalHeader.SizeOfImage;
    SIZE_T length, copied = 0;
    const void *address = image_rva(module, rva, 1);
    length = size - rva;
    if (length > 96) length = 96;
    if (!ReadProcessMemory(GetCurrentProcess(), address, text, length, &copied) ||
        copied != length || !memchr(text, 0, length)) fatal("invalid image string");
}

static void code_rva(HMODULE module, DWORD rva)
{
    IMAGE_NT_HEADERS *nt = image_headers(module);
    IMAGE_SECTION_HEADER *sections = IMAGE_FIRST_SECTION(nt);
    SIZE_T i;
    image_rva(module, (ULONG_PTR)((BYTE *)sections - (BYTE *)module),
              nt->FileHeader.NumberOfSections * sizeof(*sections));
    image_rva(module, rva, 1);
    for (i = 0; i < nt->FileHeader.NumberOfSections; ++i)
    {
        DWORD length = sections[i].Misc.VirtualSize;
        if (length < sections[i].SizeOfRawData) length = sections[i].SizeOfRawData;
        if (rva >= sections[i].VirtualAddress && rva - sections[i].VirtualAddress < length &&
            (sections[i].Characteristics & (IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE)) ==
            (IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE)) return;
    }
    fatal("entry/export does not point into an executable code section");
}

static entry_function audit_headers(HMODULE module, int report)
{
    static const char builtin_signature[] = "Wine builtin DLL";
    static const unsigned int absent[] = {
        IMAGE_DIRECTORY_ENTRY_RESOURCE, IMAGE_DIRECTORY_ENTRY_TLS,
        IMAGE_DIRECTORY_ENTRY_BOUND_IMPORT, IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT,
        IMAGE_DIRECTORY_ENTRY_COM_DESCRIPTOR
    };
    IMAGE_NT_HEADERS *nt = image_headers(module);
    IMAGE_OPTIONAL_HEADER *opt = &nt->OptionalHeader;
    int builtin = string_equals((ULONG_PTR)((BYTE *)module + sizeof(IMAGE_DOS_HEADER)), builtin_signature);
    entry_function entry;
    void *address;
    SIZE_T i;
#ifdef _WIN64
    const unsigned int major = 5, minor = 2;
#else
    const unsigned int major = 4, minor = 0;
#endif
    if (opt->Subsystem != IMAGE_SUBSYSTEM_NATIVE || opt->MajorOperatingSystemVersion != 4 ||
        opt->MinorOperatingSystemVersion != 0 || opt->MajorSubsystemVersion != major ||
        opt->MinorSubsystemVersion != minor || !(nt->FileHeader.Characteristics & IMAGE_FILE_DLL) ||
        !(nt->FileHeader.Characteristics & IMAGE_FILE_EXECUTABLE_IMAGE))
        fatal("wrong native subsystem, versions or PE DLL/executable flags");
    /* This difference is necessary for Wine's driver heuristic, not behavior to
     * normalize into the paired trace. Both lanes must meet their own layout. */
    if (opt->SectionAlignment != (builtin ? 4096u : 512u) ||
        (!builtin && opt->FileAlignment != 512) ||
        (builtin && opt->FileAlignment != 512 && opt->FileAlignment != 4096))
        fatal("unsupported builtin/native PE alignment");
    for (i = 0; i < ARRAY_COUNT(absent); ++i)
        if (opt->DataDirectory[absent[i]].VirtualAddress || opt->DataDirectory[absent[i]].Size)
            fatal("unexpected resources, TLS, bound/delay imports or CLR startup");
    code_rva(module, opt->AddressOfEntryPoint);
    address = image_rva(module, opt->AddressOfEntryPoint, 1);
    if (sizeof(entry) != sizeof(address)) fatal("entry pointer size");
    memcpy(&entry, &address, sizeof(entry));
    if (report)
        printf("pe subsystem=native version=%u.%u os=4.0 dll=1 entry=code resources=0 tls=0\n", major, minor);
    return entry;
}

static void audit_exports(HMODULE module, int report)
{
    static const char *missing[] = {
        "DriverEntry", "_DriverEntry@8", "DriverEntry@8", "DllMain", "_DllMain@12",
        "DllMain@12", "mpf_wmilib_entry", "dllinitialize", "NoSuchExport"
    };
    static const WORD missing_ordinals[] = {0, 6, 65535};
    IMAGE_NT_HEADERS *nt = image_headers(module);
    IMAGE_DATA_DIRECTORY data = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXPORT];
    IMAGE_EXPORT_DIRECTORY *table = image_rva(module, data.VirtualAddress, sizeof(*table));
    DWORD *names, *functions;
    WORD *ordinals;
    SIZE_T i;
    unsigned int seen = 0;
    char text[96];
    if (data.Size < sizeof(*table)) fatal("short export directory");
    image_rva(module, data.VirtualAddress, data.Size);
    if (table->Base != 1 || table->NumberOfFunctions != ARRAY_COUNT(stubs) ||
        table->NumberOfNames != ARRAY_COUNT(stubs)) fatal("expected exactly five named ordinal exports");
    image_text(module, table->Name, text);
    if (_stricmp(text, "wmilib.sys")) fatal("wrong PE export module identity");
    names = image_rva(module, table->AddressOfNames, ARRAY_COUNT(stubs) * sizeof(*names));
    functions = image_rva(module, table->AddressOfFunctions, ARRAY_COUNT(stubs) * sizeof(*functions));
    ordinals = image_rva(module, table->AddressOfNameOrdinals, ARRAY_COUNT(stubs) * sizeof(*ordinals));
    for (i = 0; i < ARRAY_COUNT(stubs); ++i)
    {
        WORD index = ordinals[i];
        if (index >= ARRAY_COUNT(stubs) || (seen & (1u << index))) fatal("duplicate/invalid export ordinal");
        image_text(module, names[i], text);
        if (strcmp(text, stubs[index].name)) fatal("wrong export name or ordinal");
        seen |= 1u << index;
        if (!functions[index] || (functions[index] >= data.VirtualAddress &&
            functions[index] - data.VirtualAddress < data.Size)) fatal("export hole or forwarder");
        if (functions[index] == nt->OptionalHeader.AddressOfEntryPoint) fatal("DriverEntry exported as a stub");
        code_rva(module, functions[index]);
    }
    if (seen != 31) fatal("incomplete export table");
    if (report) printf("exports base=1 functions=5 names=5 code=5 forwarders=0 entry_exported=0\n");
    for (i = 0; i < ARRAY_COUNT(stubs); ++i)
    {
        FARPROC named = GetProcAddress(module, stubs[i].name);
        FARPROC ordinal = GetProcAddress(module, MAKEINTRESOURCEA(stubs[i].ordinal));
        if (!named || named != ordinal || (ULONG_PTR)named != (ULONG_PTR)module + functions[i])
            fatal("export name, ordinal and code RVA disagree");
        if (report) printf("export ordinal=%u name=%s named=1 ordinal_present=1 same=1\n",
                           (unsigned int)stubs[i].ordinal, stubs[i].name);
    }
    for (i = 0; i < ARRAY_COUNT(missing); ++i)
        if (GetProcAddress(module, missing[i])) fatal("unexpected entry, startup or alias export");
    for (i = 0; i < ARRAY_COUNT(missing_ordinals); ++i)
        if (GetProcAddress(module, MAKEINTRESOURCEA(missing_ordinals[i]))) fatal("unexpected ordinal");
    if (report) printf("missing names=9 ordinals=3 absent=1\n");
}

static ULONG_PTR *raise_slot(HMODULE module, int report)
{
    IMAGE_DATA_DIRECTORY data = image_headers(module)->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT];
    IMAGE_IMPORT_DESCRIPTOR *imports;
    IMAGE_THUNK_DATA *names, *slots;
    const IMAGE_IMPORT_DESCRIPTOR zero = {0};
    FARPROC expected;
    char text[96];
    if (data.Size < 2 * sizeof(*imports)) fatal("short import directory");
    imports = image_rva(module, data.VirtualAddress, data.Size);
    if (!imports[0].Name || memcmp(&imports[1], &zero, sizeof(zero))) fatal("expected one import descriptor");
    image_text(module, imports[0].Name, text);
    if (_stricmp(text, "kernel32.dll")) fatal("unexpected import DLL");
    names = image_rva(module, imports[0].OriginalFirstThunk, 2 * sizeof(*names));
    slots = image_rva(module, imports[0].FirstThunk, 2 * sizeof(*slots));
    if (!names[0].u1.AddressOfData || IMAGE_SNAP_BY_ORDINAL(names[0].u1.Ordinal) ||
        names[1].u1.AddressOfData || slots[1].u1.Function) fatal("expected exactly one named import");
    image_rva(module, (ULONG_PTR)names[0].u1.AddressOfData, sizeof(WORD) + sizeof("RaiseException"));
    image_text(module, (DWORD)names[0].u1.AddressOfData + sizeof(WORD), text);
    if (strcmp(text, "RaiseException")) fatal("unexpected imported function or DLL startup dependency");
    expected = GetProcAddress(GetModuleHandleA("kernel32.dll"), "RaiseException");
    if (!expected || slots[0].u1.Function != (ULONG_PTR)expected) fatal("RaiseException import not resolved");
    if (report) printf("imports dll=kernel32.dll functions=1 name=RaiseException resolved=1\n");
    return &slots[0].u1.Function;
}

static void write_slot(ULONG_PTR *slot, ULONG_PTR value)
{
    DWORD old, ignored;
    if (!VirtualProtect(slot, sizeof(*slot), PAGE_READWRITE, &old)) fatal("unprotect RaiseException IAT");
    *slot = value;
    if (!VirtualProtect(slot, sizeof(*slot), old, &ignored)) fatal("restore RaiseException IAT protection");
}

/* MinGW deliberately hides these fields. This is the stable Wine/NT loader
 * prefix, not an implementation header; only the fields below are inspected.
 * List traversal is performed on the main thread with the worker joined. */
struct loader_entry {
    LIST_ENTRY load_links, memory_links, initialization_links;
    void *base, *entry;
    ULONG size;
    UNICODE_STRING full_name, base_name;
    ULONG flags;
};
#ifdef _WIN64
_Static_assert(offsetof(struct loader_entry, entry) == 0x38, "x64 loader entry offset");
_Static_assert(offsetof(struct loader_entry, flags) == 0x68, "x64 loader flags offset");
#else
_Static_assert(offsetof(struct loader_entry, entry) == 0x1c, "x86 loader entry offset");
_Static_assert(offsetof(struct loader_entry, flags) == 0x34, "x86 loader flags offset");
#endif

static struct loader_entry *find_loader(HMODULE module)
{
    PPEB peb = NtCurrentTeb()->ProcessEnvironmentBlock;
    LIST_ENTRY *head, *link;
    SIZE_T visited = 0;
    struct loader_entry *result = NULL;
    if (!peb || !peb->Ldr) fatal("PEB loader missing");
    head = &peb->Ldr->InMemoryOrderModuleList;
    for (link = head->Flink; link != head; link = link->Flink)
    {
        struct loader_entry *item;
        if (!link || ++visited > 4096) fatal("invalid loader list");
        item = CONTAINING_RECORD(link, struct loader_entry, memory_links);
        if (item->base != module) continue;
        if (result) fatal("duplicate loader registration");
        result = item;
    }
    return result;
}

static void audit_loader(HMODULE module, const char *phase, int report)
{
    /* LDR_DONT_RESOLVE_REFS=2, LDR_IMAGE_IS_DLL=4. Wine represents a DRIVER by
     * leaving EntryPoint NULL and IMAGE_IS_DLL clear, not by a DRIVER flag.
     * The nonzero PE entry is callable manually but must never become DllMain. */
    struct loader_entry *item = find_loader(module);
    HMODULE from_address = NULL;
    if (!item || item->entry || (item->flags & 6) ||
        item->size != image_headers(module)->OptionalHeader.SizeOfImage ||
        !GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                           (const char *)module, &from_address) || from_address != module)
        fatal("module not registered as a resolved driver with null loader entry");
    if (report) printf("loader phase=%s registered=1 driver=1 entry_null=1 image_dll=0 resolved=1\n", phase);
}

static HMODULE load_module(const char *path, int report)
{
    char actual[MAX_PATH];
    DWORD length;
    HMODULE module = LoadLibraryA(path); /* Never DONT_RESOLVE_DLL_REFERENCES. */
    if (!module) fatal("ordinary LoadLibraryA");
    length = GetModuleFileNameA(module, actual, sizeof(actual));
    if (!length || length >= sizeof(actual) || _stricmp(actual, path)) fatal("loaded wrong module or truncated path");
    if (report)
    {
        fprintf(stderr, "%s\n", actual);
        fflush(stderr);
    }
    return module;
}

static NOINLINE void call_entry(entry_function entry, void *driver, void *path)
{
    volatile ULONG_PTR guards[4] = {UINTPTR_MAX, 0x13579bdfu, 0, 0x2468ace0u};
    volatile ULONG_PTR before, after;
    volatile NTSTATUS status = (NTSTATUS)0x7fffffff;
    READ_SP(before);
    __try
    {
        status = entry(driver, path);
    }
    __except(EXCEPTION_EXECUTE_HANDLER)
    {
        fatal("DriverEntry accessed a pointer or raised an exception");
    }
    READ_SP(after);
    if (status != 0 || before != after || guards[0] != UINTPTR_MAX || guards[1] != 0x13579bdfu ||
        guards[2] != 0 || guards[3] != 0x2468ace0u)
        fatal("DriverEntry status, stack cleanup or guards");
}

static NOINLINE void entry_matrix(entry_function entry, const char *phase)
{
    struct guarded_buffer {
        ULONG_PTR before[2];
        unsigned char bytes[512];
        ULONG_PTR after[2];
    } driver, path, original_driver, original_path;
    void *drivers[5], *paths[5];
    static const char *labels[] = {"null", "invalid", "fullwidth", "highbit", "buffer"};
    SIZE_T i, j;
    memset(&driver, 0xa5, sizeof(driver));
    memset(&path, 0x5a, sizeof(path));
    memcpy(&original_driver, &driver, sizeof(driver));
    memcpy(&original_path, &path, sizeof(path));
    drivers[0] = paths[0] = NULL;
    drivers[1] = paths[1] = (void *)(UINT_PTR)1;
    drivers[2] = paths[2] = (void *)(UINT_PTR)UINTPTR_MAX;
    drivers[3] = paths[3] = (void *)(((UINT_PTR)1 << (sizeof(UINT_PTR) * 8 - 1)) | (UINT_PTR)0x12345);
    drivers[4] = driver.bytes;
    paths[4] = path.bytes;
    for (i = 0; i < ARRAY_COUNT(drivers); ++i)
        for (j = 0; j < ARRAY_COUNT(paths); ++j)
        {
            call_entry(entry, drivers[i], paths[j]);
            if (memcmp(&driver, &original_driver, sizeof(driver)) || memcmp(&path, &original_path, sizeof(path)))
                fatal("DriverEntry changed sentinel buffers or surrounding guards");
            printf("entry phase=%s driver=%s path=%s status=00000000 writes=0 stack=1 guards=1\n",
                   phase, labels[i], labels[j]);
        }
}

static void unwind_cases(HMODULE module, entry_function entry, ULONG_PTR *slot,
                         const char *phase, unsigned int round)
{
    struct observation observations[1 + ARRAY_COUNT(stubs) * 4];
    ULONG_PTR original = *slot;
    SIZE_T i, j, k, used = 0;
    unsigned int full = round == 0;
    unsigned int total = full ? 21 : 5;
    static const char *modes[] = {"name", "ordinal"};
    if (sizeof(real_raise) != sizeof(original)) fatal("RaiseException pointer size");
    memcpy(&real_raise, &original, sizeof(real_raise));
    memset(observations, 0, sizeof(observations));
    if (full)
    {
        observations[used].expected = "positive-control";
        catch_call(local_control, &observations[used++], entry);
        printf("unwind control=local phase=initial caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1\n");
    }
    for (i = 0; i < ARRAY_COUNT(stubs); ++i)
        for (j = 0; j < (full ? 2u : 1u); ++j)
            for (k = 0; k < (full ? 2u : 1u); ++k)
            {
                unsigned int mode = full ? (unsigned int)j : round == 2;
                stub_function function;
                FARPROC proc = GetProcAddress(module, mode == 0 ? stubs[i].name : MAKEINTRESOURCEA(stubs[i].ordinal));
                struct observation *observation = &observations[used++];
                observation->expected = stubs[i].name;
                if (!proc || sizeof(function) != sizeof(proc)) fatal("stub lookup");
                memcpy(&function, &proc, sizeof(function));
                raise_calls = 0;
                retry_function = stubs[i].name;
                if (k) write_slot(slot, (ULONG_PTR)retry_raise);
                catch_call(function, observation, entry);
                if (k) write_slot(slot, original);
                if (raise_calls != (k ? 3u : 0u)) fatal("retry hook call count");
                if (k && memcmp(observation->information, first_information, sizeof(first_information)))
                    fatal("final exception changed retry string pointers");
                printf("unwind phase=%s ordinal=%u via=%s retry=%u hook_calls=%u code=%08lx flags=%08lx parameters=%lu module=wmilib.sys function=%s caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1\n",
                       phase, (unsigned int)stubs[i].ordinal, modes[mode], k ? 2u : 0u, raise_calls,
                       (unsigned long)observation->code, (unsigned long)observation->flags,
                       (unsigned long)observation->parameters, stubs[i].name);
                fflush(stdout);
            }
    if (used != total || *slot != original) fatal("incomplete catches or un-restored IAT");
    clobber_stack();
    for (i = 0; i < used; ++i) check_persistent(&observations[i]);
    active_observation = NULL;
    printf("unwind complete phase=%s catches=%u stubs=%u retry=%u controls=%u persisted=%u usable=%u\n",
           phase, total, full ? 20u : 5u, full ? 10u : 0u, full, total, total);
}

static DWORD WINAPI worker(void *argument)
{
    return InterlockedIncrement((volatile LONG *)argument) == 1 ? 37 : 38;
}

static void thread_lifecycle(HMODULE module, const char *phase)
{
    volatile LONG ran = 0;
    DWORD code = 0;
    HANDLE thread = CreateThread(NULL, 0, worker, (void *)&ran, 0, NULL);
    if (!thread || WaitForSingleObject(thread, 5000) != WAIT_OBJECT_0 ||
        !GetExitCodeThread(thread, &code) || code != 37 || ran != 1 || !CloseHandle(thread))
        fatal("thread lifecycle invoked driver startup or failed");
    audit_loader(module, phase, 0);
    printf("lifecycle phase=%s thread=1 joined=1 startup=0 driver=1\n", phase);
}

int main(int argc, char **argv)
{
    static const char *phases[] = {"initial", "reload1", "reload2"};
    SIZE_T round;
    SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX);
    SetUnhandledExceptionFilter(unhandled);
    if (argc != 2 || strlen(argv[1]) < 3 || argv[1][1] != ':' || argv[1][2] != '\\' || strchr(argv[1], '"'))
        fatal("usage: wmilib probe absolute-Windows-module-path");
    if (GetModuleHandleA(argv[1]) || GetModuleHandleA("wmilib.sys")) fatal("module already loaded before probe");
    for (round = 0; round < ARRAY_COUNT(phases); ++round)
    {
        const char *phase = phases[round];
        HMODULE module = load_module(argv[1], round == 0);
        entry_function entry = audit_headers(module, round == 0);
        ULONG_PTR *slot;
        HMODULE repeated;
        audit_exports(module, round == 0);
        slot = raise_slot(module, round == 0);
        audit_loader(module, phase, 1);
        entry_matrix(entry, phase);
        unwind_cases(module, entry, slot, phase, (unsigned int)round);
        repeated = load_module(argv[1], 0);
        if (repeated != module || !FreeLibrary(repeated) || GetModuleHandleA(argv[1]) != module)
            fatal("repeat load/refcount/unload did not retain the driver");
        audit_loader(module, phase, 0);
        call_entry(entry, NULL, NULL);
        printf("lifecycle phase=%s repeat=1 same=1 release=1 retained=1 startup=0\n", phase);
        thread_lifecycle(module, phase);
        if (!FreeLibrary(module) || GetModuleHandleA(argv[1]) || GetModuleHandleA("wmilib.sys") || find_loader(module))
            fatal("final FreeLibrary did not remove driver registration");
        printf("lifecycle phase=%s unload=1 absent=1 startup=0\n", phase);
        fflush(stdout);
    }
    printf("complete loads=6 unloads=6 reloads=2 entry_cases=75 catches=31 stubs=30 retry=10 controls=1\n");
    return 0;
}
