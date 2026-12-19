/* Actual caller-side SEH, not VEH/ExitProcess or longjmp. Compile with Clang's
 * Windows GNU headers and -fms-extensions, then link with matching MinGW GCC.
 * Every __except returns normally to its caller, in one reusable process.
 * Adapted from strmdll-runtime-oracle.c's wlanui/wmilib caller-SEH machinery.
 * Independent reference: Wine 11.22,
 * commit 9f8c4ae4d35c7ff4153267aba9618c026f5f5583,
 * dlls/d3d8thk/{d3d8thk.spec,Makefile.in}, libs/winecrt0/{dll_main.c,stub.c},
 * dlls/ntdll/loader.c and ntdll/unix/{loadorder,loader,virtual}.c.
 * All fifty-six exports have NOSTUBSIGNATURE. --policy uses recognized Windows
 * system-directory competition, never the app-local no-version heuristic.
 *
 * Usage: probe.exe ABSOLUTE-WINDOWS-PATH. No implementation headers, import
 * library or source file are used. Successful stderr contains the resolved
 * module path and Wine's 337 x64 / 674 WoW64 stub diagnostics. The Rust harness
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
typedef BOOL (WINAPI *entry_function)(HINSTANCE, DWORD, void *);

struct stub_row { WORD ordinal; const char *name; };
static const struct stub_row stubs[] = {
    {1, "OsThunkD3dContextCreate"},
    {2, "OsThunkD3dContextDestroy"},
    {3, "OsThunkD3dContextDestroyAll"},
    {4, "OsThunkD3dDrawPrimitives2"},
    {5, "OsThunkD3dValidateTextureStageState"},
    {6, "OsThunkDdAddAttachedSurface"},
    {7, "OsThunkDdAlphaBlt"},
    {8, "OsThunkDdAttachSurface"},
    {9, "OsThunkDdBeginMoCompFrame"},
    {10, "OsThunkDdBlt"},
    {11, "OsThunkDdCanCreateD3DBuffer"},
    {12, "OsThunkDdCanCreateSurface"},
    {13, "OsThunkDdColorControl"},
    {14, "OsThunkDdCreateD3DBuffer"},
    {15, "OsThunkDdCreateDirectDrawObject"},
    {16, "OsThunkDdCreateMoComp"},
    {17, "OsThunkDdCreateSurface"},
    {18, "OsThunkDdCreateSurfaceEx"},
    {19, "OsThunkDdCreateSurfaceObject"},
    {20, "OsThunkDdDeleteDirectDrawObject"},
    {21, "OsThunkDdDeleteSurfaceObject"},
    {22, "OsThunkDdDestroyD3DBuffer"},
    {23, "OsThunkDdDestroyMoComp"},
    {24, "OsThunkDdDestroySurface"},
    {25, "OsThunkDdEndMoCompFrame"},
    {26, "OsThunkDdFlip"},
    {27, "OsThunkDdFlipToGDISurface"},
    {28, "OsThunkDdGetAvailDriverMemory"},
    {29, "OsThunkDdGetBltStatus"},
    {30, "OsThunkDdGetDC"},
    {31, "OsThunkDdGetDriverInfo"},
    {32, "OsThunkDdGetDriverState"},
    {33, "OsThunkDdGetDxHandle"},
    {34, "OsThunkDdGetFlipStatus"},
    {35, "OsThunkDdGetInternalMoCompInfo"},
    {36, "OsThunkDdGetMoCompBuffInfo"},
    {37, "OsThunkDdGetMoCompFormats"},
    {38, "OsThunkDdGetMoCompGuids"},
    {39, "OsThunkDdGetScanLine"},
    {40, "OsThunkDdLock"},
    {41, "OsThunkDdLockD3D"},
    {42, "OsThunkDdQueryDirectDrawObject"},
    {43, "OsThunkDdQueryMoCompStatus"},
    {44, "OsThunkDdReenableDirectDrawObject"},
    {45, "OsThunkDdReleaseDC"},
    {46, "OsThunkDdRenderMoComp"},
    {47, "OsThunkDdResetVisrgn"},
    {48, "OsThunkDdSetColorKey"},
    {49, "OsThunkDdSetExclusiveMode"},
    {50, "OsThunkDdSetGammaRamp"},
    {51, "OsThunkDdSetOverlayPosition"},
    {52, "OsThunkDdUnattachSurface"},
    {53, "OsThunkDdUnlock"},
    {54, "OsThunkDdUnlockD3D"},
    {55, "OsThunkDdUpdateOverlay"},
    {56, "OsThunkDdWaitForVerticalBlank"}
};
_Static_assert(ARRAY_COUNT(stubs) == 56, "source export inventory");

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
    fprintf(stderr, "d3d8thk failure: %s (last-error=%lu)\n", message, (unsigned long)GetLastError());
    fflush(NULL);
    ExitProcess(91);
}

/* Presence tracking is count-sized and rejects duplicate/invalid ordinals. */
static int mark_export_seen(unsigned char seen[ARRAY_COUNT(stubs)], SIZE_T index)
{
    if (index >= ARRAY_COUNT(stubs) || seen[index]) return 0;
    seen[index] = 1;
    return 1;
}

static void check_seen_boundaries(void)
{
    struct {
        ULONG_PTR before;
        unsigned char seen[ARRAY_COUNT(stubs)];
        ULONG_PTR after;
    } guarded = {0x13579bdfu, {0}, UINTPTR_MAX};
    unsigned char saved[ARRAY_COUNT(stubs)], expected[ARRAY_COUNT(stubs)] = {0};
    static const SIZE_T boundaries[] = {0, 1, 31, 32, 54, 55};
    static const SIZE_T invalid[] = {56, 57, 65535};
    SIZE_T i, j;
    for (i = 0; i < ARRAY_COUNT(boundaries); ++i)
    {
        if (!mark_export_seen(guarded.seen, boundaries[i])) fatal("seen boundary mark failed");
        expected[boundaries[i]] = 1;
        for (j = 0; j < ARRAY_COUNT(stubs); ++j)
            if (guarded.seen[j] != expected[j]) fatal("seen boundary alias or stray write");
    }
    memcpy(saved, guarded.seen, sizeof(saved));
    for (i = 0; i < ARRAY_COUNT(boundaries); ++i)
        if (mark_export_seen(guarded.seen, boundaries[i]) || memcmp(saved, guarded.seen, sizeof(saved)))
            fatal("duplicate seen boundary accepted or written");
    for (i = 0; i < ARRAY_COUNT(invalid); ++i)
        if (mark_export_seen(guarded.seen, invalid[i]) || memcmp(saved, guarded.seen, sizeof(saved)))
            fatal("out-of-range seen boundary accepted or written");
    for (i = 0; i < ARRAY_COUNT(stubs); ++i)
        if (!guarded.seen[i] && !mark_export_seen(guarded.seen, i)) fatal("seen completion mark failed");
    for (i = 0; i < ARRAY_COUNT(stubs); ++i)
        if (guarded.seen[i] != 1) fatal("seen completion missing element");
    if (guarded.before != 0x13579bdfu || guarded.after != UINTPTR_MAX)
        fatal("seen boundary guards overwritten");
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
    int module_ok = readable && string_equals(saved[0], "d3d8thk.dll");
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
    if (entry((HINSTANCE)(UINT_PTR)UINTPTR_MAX, DLL_THREAD_ATTACH, (void *)(UINT_PTR)INTPTR_MIN) != TRUE)
        fatal("DLL entry unusable after unwind");
    event = CreateEventA(NULL, TRUE, FALSE, NULL);
    if (!event || !SetEvent(event) || WaitForSingleObject(event, 0) != WAIT_OBJECT_0 || !CloseHandle(event))
        fatal("process unusable after unwind");
}

static NOINLINE void WINAPI local_control(void)
{
    ULONG_PTR information[2] = {(ULONG_PTR)"d3d8thk.dll", (ULONG_PTR)"positive-control"};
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

    static const unsigned int absent[] = {
        IMAGE_DIRECTORY_ENTRY_TLS,
        IMAGE_DIRECTORY_ENTRY_BOUND_IMPORT, IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT,
        IMAGE_DIRECTORY_ENTRY_COM_DESCRIPTOR
    };
    IMAGE_NT_HEADERS *nt = image_headers(module);
    IMAGE_OPTIONAL_HEADER *opt = &nt->OptionalHeader;

    entry_function entry;
    void *address;
    SIZE_T i;
    if (opt->Subsystem != IMAGE_SUBSYSTEM_WINDOWS_CUI || opt->MajorOperatingSystemVersion != 4 ||
        opt->MinorOperatingSystemVersion != 0 || opt->MajorSubsystemVersion != 6 ||
        opt->MinorSubsystemVersion != 0 || !(nt->FileHeader.Characteristics & IMAGE_FILE_DLL) ||
        !(nt->FileHeader.Characteristics & IMAGE_FILE_EXECUTABLE_IMAGE))
        fatal("wrong DLL subsystem, versions or PE flags");
    if (opt->DllCharacteristics & 0x10) fatal("unexpected prefer-native DllCharacteristics bit");
#ifdef _WIN64
    if (opt->DllCharacteristics != 0x0160) fatal("wrong ordinary x64 DllCharacteristics");
#else
    if (opt->DllCharacteristics != 0x0140) fatal("wrong ordinary x86 DllCharacteristics");
#endif
    if (!opt->DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE].VirtualAddress ||
        !opt->DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE].Size) fatal("missing version resource directory");
    if ((opt->SectionAlignment != 4096 && opt->SectionAlignment != 512) ||
        (opt->FileAlignment != 512 && opt->FileAlignment != 4096) ||
        opt->SectionAlignment < opt->FileAlignment)
        fatal("unsupported PE alignment");
    for (i = 0; i < ARRAY_COUNT(absent); ++i)
        if (opt->DataDirectory[absent[i]].VirtualAddress || opt->DataDirectory[absent[i]].Size)
            fatal("unexpected TLS, bound/delay imports or CLR startup");
    code_rva(module, opt->AddressOfEntryPoint);
    address = image_rva(module, opt->AddressOfEntryPoint, 1);
    if (sizeof(entry) != sizeof(address)) fatal("entry pointer size");
    memcpy(&entry, &address, sizeof(entry));
    if (report)
        printf("pe subsystem=console version=6.0 os=4.0 dll=1 entry=code resources=1 tls=0 prefer_native=0 characteristics=%04x\n",
               (unsigned int)opt->DllCharacteristics);
    return entry;
}

static void audit_exports(HMODULE module, int report)
{
    static const char *missing[] = {
        "DllMain", "_DllMain@12", "DllMain@12", "d3d8thk_entry", "osThunkD3dContextCreate",
        "OsThunkD3dContextCreate@0", "_OsThunkD3dContextCreate@0", "NoSuchExport",
        "OsThunkDdWaitForVerticalBlank@0"
    };
    static const WORD missing_ordinals[] = {0, 57, 65535};
    IMAGE_NT_HEADERS *nt = image_headers(module);
    IMAGE_DATA_DIRECTORY data = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXPORT];
    IMAGE_EXPORT_DIRECTORY *table = image_rva(module, data.VirtualAddress, sizeof(*table));
    DWORD *names, *functions;
    WORD *ordinals;
    SIZE_T i;
    unsigned char seen[ARRAY_COUNT(stubs)] = {0};
    char text[96];
    if (data.Size < sizeof(*table)) fatal("short export directory");
    image_rva(module, data.VirtualAddress, data.Size);
    if (table->Base != 1 || table->NumberOfFunctions != ARRAY_COUNT(stubs) ||
        table->NumberOfNames != ARRAY_COUNT(stubs)) fatal("expected exactly fifty-six named ordinal exports");
    image_text(module, table->Name, text);
    if (_stricmp(text, "d3d8thk.dll")) fatal("wrong PE export module identity");
    names = image_rva(module, table->AddressOfNames, ARRAY_COUNT(stubs) * sizeof(*names));
    functions = image_rva(module, table->AddressOfFunctions, ARRAY_COUNT(stubs) * sizeof(*functions));
    ordinals = image_rva(module, table->AddressOfNameOrdinals, ARRAY_COUNT(stubs) * sizeof(*ordinals));
    for (i = 0; i < ARRAY_COUNT(stubs); ++i)
    {
        WORD index = ordinals[i];
        if (!mark_export_seen(seen, index)) fatal("duplicate/invalid export ordinal");
        image_text(module, names[i], text);
        if (strcmp(text, stubs[index].name)) fatal("wrong export name or ordinal");

        if (!functions[index] || (functions[index] >= data.VirtualAddress &&
            functions[index] - data.VirtualAddress < data.Size)) fatal("export hole or forwarder");
        if (functions[index] == nt->OptionalHeader.AddressOfEntryPoint) fatal("DLL entry exported as a stub");
        code_rva(module, functions[index]);
    }
    for (i = 0; i < ARRAY_COUNT(stubs); ++i)
        if (seen[i] != 1) fatal("incomplete export table");
    if (report) printf("exports base=1 functions=56 names=56 code=56 forwarders=0 entry_exported=0\n");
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

struct import_slots { ULONG_PTR *raise, *disable; };
static struct import_slots audit_imports(HMODULE module, int report)
{
    IMAGE_DATA_DIRECTORY data = image_headers(module)->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT];
    IMAGE_IMPORT_DESCRIPTOR *imports;
    IMAGE_THUNK_DATA *names, *slots;
    const IMAGE_IMPORT_DESCRIPTOR zero = {0};
    struct import_slots result = {NULL, NULL};
    SIZE_T i;
    char text[96];
    if (data.Size < 2 * sizeof(*imports)) fatal("short import directory");
    imports = image_rva(module, data.VirtualAddress, data.Size);
    if (!imports[0].Name || memcmp(&imports[1], &zero, sizeof(zero))) fatal("expected one import descriptor");
    image_text(module, imports[0].Name, text);
    if (_stricmp(text, "kernel32.dll")) fatal("unexpected import DLL");
    names = image_rva(module, imports[0].OriginalFirstThunk, 3 * sizeof(*names));
    slots = image_rva(module, imports[0].FirstThunk, 3 * sizeof(*slots));
    if (names[2].u1.AddressOfData || slots[2].u1.Function) fatal("expected exactly two named imports");
    for (i = 0; i < 2; ++i) {
        FARPROC expected;
        if (!names[i].u1.AddressOfData || IMAGE_SNAP_BY_ORDINAL(names[i].u1.Ordinal)) fatal("ordinal/missing import");
        image_rva(module, (ULONG_PTR)names[i].u1.AddressOfData, sizeof(WORD) + 1);
        image_text(module, (DWORD)names[i].u1.AddressOfData + sizeof(WORD), text);
        expected = GetProcAddress(GetModuleHandleA("kernel32.dll"), text);
        if (!expected || slots[i].u1.Function != (ULONG_PTR)expected) fatal("import not resolved");
        if (!strcmp(text, "RaiseException") && !result.raise) result.raise = &slots[i].u1.Function;
        else if (!strcmp(text, "DisableThreadLibraryCalls") && !result.disable) result.disable = &slots[i].u1.Function;
        else fatal("unexpected or duplicate imported function");
    }
    if (!result.raise || !result.disable) fatal("missing import");
    if (report) printf("imports dll=kernel32.dll functions=2 names=DisableThreadLibraryCalls,RaiseException resolved=1\n");
    return result;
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
    /* Source-proven real loader effects: IMAGE_IS_DLL, NO_DLL_CALLS from the
     * actual process attach, PROCESS_ATTACHED; DONT_RESOLVE_REFS must be clear. */
    struct loader_entry *item = find_loader(module);
    HMODULE from_address = NULL;
    IMAGE_NT_HEADERS *nt = image_headers(module);
    if (!item || item->entry != (BYTE *)module + nt->OptionalHeader.AddressOfEntryPoint ||
        (item->flags & 0x000c0006) != 0x000c0004 ||
        item->size != nt->OptionalHeader.SizeOfImage ||
        !GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                           (const char *)module, &from_address) || from_address != module)
        fatal("module not registered as attached DLL with thread calls disabled");
    if (report) printf("loader phase=%s registered=1 entry_matches=1 image_dll=1 attached=1 no_thread_calls=1 resolved=1\n", phase);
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

static unsigned int disable_calls;
static HINSTANCE disable_seen;
static BOOL disable_result;
static BOOL WINAPI record_disable(HMODULE module)
{
    ++disable_calls;
    disable_seen = module;
    SetLastError(0x76543210u);
    return disable_result;
}
static NOINLINE void call_entry(entry_function entry, HINSTANCE instance, DWORD reason, void *reserved)
{
    volatile ULONG_PTR guards[4] = {UINTPTR_MAX, 0x13579bdfu, 0, 0x2468ace0u};
    volatile ULONG_PTR before, after;
    volatile BOOL result = 0;
    DWORD error;
    disable_calls = 0;
    disable_seen = (HINSTANCE)(UINT_PTR)0x2468aceu;
    SetLastError(0x12345678u);
    READ_SP(before);
    __try { result = entry(instance, reason, reserved); }
    __except(EXCEPTION_EXECUTE_HANDLER) { fatal("DLL entry accessed a pointer or raised an exception"); }
    READ_SP(after);
    error = GetLastError();
    if (result != TRUE || before != after || guards[0] != UINTPTR_MAX || guards[1] != 0x13579bdfu ||
        guards[2] != 0 || guards[3] != 0x2468ace0u)
        fatal("DLL entry BOOL, stack cleanup or guards");
    if (disable_calls != (reason == DLL_PROCESS_ATTACH ? 1u : 0u) ||
        disable_seen != (reason == DLL_PROCESS_ATTACH ? instance : (HINSTANCE)(UINT_PTR)0x2468aceu) ||
        error != (reason == DLL_PROCESS_ATTACH ? 0x76543210u : 0x12345678u))
        fatal("DLL entry attach dispatch, full-width instance or backend last-error");
}
static NOINLINE void entry_matrix(HMODULE module, entry_function entry, ULONG_PTR *slot, const char *phase)
{
    struct guarded_buffer { ULONG_PTR before[2]; unsigned char bytes[512]; ULONG_PTR after[2]; } instance, reserved, saved_instance, saved_reserved;
    static const char *instances[] = {"null", "invalid", "fullwidth", "highbit", "buffer", "module"};
    static const char *reserved_labels[] = {"null", "invalid", "fullwidth", "highbit", "buffer"};
    static const DWORD reasons[] = {0, 1, 2, 3, 4, 0xffffffffu, 0x10001u, 0x80000001u};
    static const DWORD results[] = {0, 1, 0xffffffffu, 0x80000000u};
    HINSTANCE inst[6]; void *res[5];
    ULONG_PTR original = *slot;
    SIZE_T i, j, r, h;
    memset(&instance, 0xa5, sizeof(instance)); memset(&reserved, 0x5a, sizeof(reserved));
    memcpy(&saved_instance, &instance, sizeof(instance)); memcpy(&saved_reserved, &reserved, sizeof(reserved));
    inst[0] = NULL; inst[1] = (HINSTANCE)(UINT_PTR)1; inst[2] = (HINSTANCE)(UINT_PTR)UINTPTR_MAX;
    inst[3] = (HINSTANCE)(((UINT_PTR)1 << (sizeof(UINT_PTR)*8-1)) | 0x12345u);
    inst[4] = (HINSTANCE)instance.bytes; inst[5] = module;
    res[0] = NULL; res[1] = (void *)(UINT_PTR)1; res[2] = (void *)(UINT_PTR)UINTPTR_MAX;
    res[3] = (void *)(((UINT_PTR)1 << (sizeof(UINT_PTR)*8-1)) | 0x54321u); res[4] = reserved.bytes;
    write_slot(slot, (ULONG_PTR)record_disable);
    for (i = 0; i < ARRAY_COUNT(inst); ++i)
        for (j = 0; j < ARRAY_COUNT(res); ++j)
            for (r = 0; r < ARRAY_COUNT(reasons); ++r)
                for (h = 0; h < ARRAY_COUNT(results); ++h) {
                    disable_result = (BOOL)results[h];
                    call_entry(entry, inst[i], reasons[r], res[j]);
                    if (memcmp(&instance, &saved_instance, sizeof(instance)) || memcmp(&reserved, &saved_reserved, sizeof(reserved)))
                        fatal("DLL entry changed sentinel buffers or surrounding guards");
                    printf("entry phase=%s instance=%s reserved=%s reason=%08lx backend=%08lx result=00000001 calls=%u instance_exact=1 error=%08lx writes=0 stack=1 guards=1\n",
                           phase, instances[i], reserved_labels[j], (unsigned long)reasons[r], (unsigned long)results[h],
                           disable_calls, reasons[r] == DLL_PROCESS_ATTACH ? 0x76543210ul : 0x12345678ul);
                }
    write_slot(slot, original);
    if (*slot != original) fatal("DisableThreadLibraryCalls IAT not restored");
    printf("entry complete phase=%s cases=960 restored=1\n", phase);
}

static void unwind_cases(HMODULE module, entry_function entry, ULONG_PTR *slot,
                         const char *phase, unsigned int round)
{
    /* Only result storage is static; real SEH frames and their guards remain
     * automatic. Keep the verified x86 observation-storage arrangement. */
    static struct observation observations[1 + ARRAY_COUNT(stubs) * 4];
    ULONG_PTR original = *slot;
    SIZE_T i, j, k, used = 0;
    unsigned int full = round == 0;
    unsigned int total = full ? 225 : 56;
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
                printf("unwind phase=%s ordinal=%u via=%s retry=%u hook_calls=%u code=%08lx flags=%08lx parameters=%lu module=d3d8thk.dll function=%s caught=1 finally=1 abnormal=1 continued=1 stack=1 persistent=1 usable=1\n",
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
           phase, total, full ? 224u : 56u, full ? 112u : 0u, full, total, total);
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
        fatal("thread lifecycle failed");
    audit_loader(module, phase, 0);
    printf("lifecycle phase=%s thread=1 joined=1 no_thread_calls=1 attached=1\n", phase);
}

#include "resources.h"

/* The unused DOS e_res2 bytes contain a per-competitor identity tag. Hash the
 * entire mapped DOS header, independently of pathname and builtin marker.
 * This region is neither relocated nor an IAT slot; retain the raw hash. */
static uint64_t mapped_fingerprint(HMODULE module)
{
    const BYTE *header = (const BYTE *)module;
    uint64_t hash = UINT64_C(14695981039346656037);
    SIZE_T i;
    image_headers(module);
    for (i = 0; i < sizeof(IMAGE_DOS_HEADER); ++i)
        hash = (hash ^ header[i]) * UINT64_C(1099511628211);
    return hash;
}
static void policy_case(const char *order)
{
    static const char *orders[] = {"default", "n", "n,b", "b", "b,n", "disabled"};
    char environment[80], expected[80], path[MAX_PATH], actual[MAX_PATH];
    const char *wanted = NULL;
    DWORD length, error;
    HMODULE module;
    IMAGE_NT_HEADERS *nt;
    uint64_t fingerprint;
    unsigned int builtin, prefer, characteristics;
    SIZE_T i;
    for (i = 0; i < ARRAY_COUNT(orders); ++i) if (!strcmp(order, orders[i])) break;
    if (i == ARRAY_COUNT(orders)) fatal("unknown policy order");
    if (strcmp(order, "default"))
    {
        snprintf(expected, sizeof(expected), "d3d8thk=%s", !strcmp(order, "disabled") ? "" : order);
        wanted = expected;
    }
    SetLastError(0);
    length = GetEnvironmentVariableA("WINEDLLOVERRIDES", environment, sizeof(environment));
    error = GetLastError();
    if (wanted ? (!length || length >= sizeof(environment) || strcmp(wanted, environment)) :
                 (length != 0 || error != ERROR_ENVVAR_NOT_FOUND))
        fatal("policy override environment mismatch (default must be absent)");
    SetLastError(0);
    if (GetEnvironmentVariableA("WINEDLLPATH", environment, sizeof(environment)) || GetLastError() != ERROR_ENVVAR_NOT_FOUND)
        fatal("policy must not use WINEDLLPATH");
#ifdef _WIN64
    length = GetSystemDirectoryA(path, sizeof(path));
    if (!length || _stricmp(path, "C:\\windows\\system32")) fatal("policy system32 directory");
#else
    length = GetSystemWow64DirectoryA(path, sizeof(path));
    if (!length || _stricmp(path, "C:\\windows\\syswow64")) fatal("policy syswow64 directory");
#endif
    if (length + sizeof("\\d3d8thk.dll") > sizeof(path)) fatal("policy path length");
    strcat(path, "\\d3d8thk.dll");
    if (GetModuleHandleA("d3d8thk.dll") || GetModuleHandleA(path)) fatal("policy module already loaded");
    SetLastError(0);
    module = LoadLibraryA(path);
    error = GetLastError();
    if (!module)
    {
        if (error != ERROR_MOD_NOT_FOUND || GetModuleHandleA("d3d8thk.dll")) fatal("policy unexpected load failure");
        printf("policy loaded=0 error=%lu\n", (unsigned long)error);
        return;
    }
    length = GetModuleFileNameA(module, actual, sizeof(actual));
    if (!length || length >= sizeof(actual) || _stricmp(actual, path)) fatal("policy wrong loaded system path");
    fprintf(stderr, "%s\n", actual);
    nt = image_headers(module);
    builtin = !memcmp((const BYTE *)module + 64, "Wine builtin DLL", 16);
    characteristics = nt->OptionalHeader.DllCharacteristics;
    prefer = !!(characteristics & 0x10);
#ifdef _WIN64
    if ((characteristics & ~0x10u) != 0x0160)
        fatal("policy changed ordinary x64 DllCharacteristics");
#else
    if ((characteristics & ~0x10u) != 0x0140)
        fatal("policy changed ordinary x86 DllCharacteristics");
#endif
    fingerprint = mapped_fingerprint(module);
    audit_exports(module, 0);
    audit_imports(module, 0);
    audit_loader(module, "policy", 0);
    resource_bytes(module, "policy", "loaded", 0);
    if (!FreeLibrary(module) || GetModuleHandleA(path) || GetModuleHandleA("d3d8thk.dll") || find_loader(module))
        fatal("policy unload did not remove registration");
    printf("policy loaded=1 marker=%u classification=%s prefer_native=%u characteristics=%04x fingerprint=%016llx loader=1 unload=1 absent=1\n",
           builtin, builtin ? "builtin" : "native", prefer,
           characteristics, (unsigned long long)fingerprint);
}

int main(int argc, char **argv)
{
    static const char *phases[] = {"initial", "reload1", "reload2"};
    SIZE_T round;
    SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX);
    SetUnhandledExceptionFilter(unhandled);
    check_seen_boundaries();
    if (argc == 3 && !strcmp(argv[1], "--policy"))
    {
        policy_case(argv[2]);
        return 0;
    }
    if (argc == 3 && (!strcmp(argv[1], "--resources") || !strcmp(argv[1], "--altered-resources") ||
                      !strcmp(argv[1], "--wrong-resource-handle")))
    {
        resource_lifecycles(argv[2], !strcmp(argv[1], "--wrong-resource-handle"),
                            !strcmp(argv[1], "--altered-resources"));
        return 0;
    }
    if (argc != 2 || strlen(argv[1]) < 3 || argv[1][1] != ':' || argv[1][2] != '\\' || strchr(argv[1], '"'))
        fatal("usage: d3d8thk probe absolute-Windows-module-path");
    if (GetModuleHandleA(argv[1]) || GetModuleHandleA("d3d8thk.dll")) fatal("module already loaded before probe");
    for (round = 0; round < ARRAY_COUNT(phases); ++round)
    {
        const char *phase = phases[round];
        HMODULE module = load_module(argv[1], round == 0);
        entry_function entry = audit_headers(module, round == 0);
        struct import_slots slots;
        HMODULE repeated;
        audit_exports(module, round == 0);
        slots = audit_imports(module, round == 0);
        audit_loader(module, phase, 1);
        resource_bytes(module, "normal", phase, 0);
        entry_matrix(module, entry, slots.disable, phase);
        unwind_cases(module, entry, slots.raise, phase, (unsigned int)round);
        repeated = load_module(argv[1], 0);
        if (repeated != module || !FreeLibrary(repeated) || GetModuleHandleA(argv[1]) != module)
            fatal("repeat load/refcount/unload did not retain the DLL");
        audit_loader(module, phase, 0);
        if (entry(NULL, DLL_THREAD_ATTACH, NULL) != TRUE) fatal("DLL entry after repeated load");
        printf("lifecycle phase=%s repeat=1 same=1 release=1 retained=1 attached=1\n", phase);
        thread_lifecycle(module, phase);
        if (!FreeLibrary(module) || GetModuleHandleA(argv[1]) || GetModuleHandleA("d3d8thk.dll") || find_loader(module))
            fatal("final FreeLibrary did not remove DLL registration");
        printf("lifecycle phase=%s unload=1 absent=1\n", phase);
        fflush(stdout);
    }
    printf("complete loads=6 unloads=6 reloads=2 entry_cases=2880 catches=337 stubs=336 retry=112 controls=1\n");
    return 0;
}
