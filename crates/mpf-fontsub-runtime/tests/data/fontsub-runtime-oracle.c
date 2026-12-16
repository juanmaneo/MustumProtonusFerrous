/* Wine 11.22, 9f8c4ae4d35c7ff4153267aba9618c026f5f5583:
 * dlls/fontsub/main.c and include/fontsub.h. No import library or font parser.
 * Assertions here and independently generated Rust traces are both mandatory.
 */
#include <windows.h>
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <string.h>

#define COUNT(a) (sizeof(a) / sizeof((a)[0]))
#define READ_SP(v) __asm__ __volatile__("mov %%" SP_REGISTER ", %0" : "=r"(v))
#ifdef _WIN64
#define SP_REGISTER "rsp"
#else
#define SP_REGISTER "esp"
#endif
#define INITIAL_ERROR ((DWORD)0x12345678)
#define CALLBACK_ERROR ((DWORD)0x43504650)
#define LEN_A ((ULONG)0x11223344)
#define LEN_B ((ULONG)0x55667788)

typedef void *(__cdecl *alloc_function)(size_t);
typedef void *(__cdecl *realloc_function)(void *, size_t);
typedef void (__cdecl *free_function)(void *);
/* Exactly seventeen cdecl arguments, including seven unsigned-short scalars. */
typedef ULONG (__cdecl *create_function)(const unsigned char *, ULONG, unsigned char **,
    ULONG *, ULONG *, unsigned short, unsigned short, unsigned short, unsigned short,
    unsigned short, unsigned short, const unsigned short *, unsigned short,
    alloc_function, realloc_function, free_function, void *);

/* Standalone assembly call frame: no compiler-generated epilogue can restore a
 * damaged nonvolatile register before the checks. `args` holds the exact 17
 * Windows C ABI slots, and the frame preserves our own caller's registers. */
struct register_call {
    create_function function;
    ULONG_PTR args[17];
    ULONG result, preserved, inject;
};
void __cdecl register_call(struct register_call *call);
#ifdef _WIN64
_Static_assert(offsetof(struct register_call, args) == 8 &&
               offsetof(struct register_call, result) == 144 &&
               offsetof(struct register_call, preserved) == 148 &&
               offsetof(struct register_call, inject) == 152, "x64 assembly layout");
#define SAVE_XMM(n, offset) "movdqu %xmm" #n ", " #offset "(%rsp)\n\t"
#define LOAD_CANARY_XMM(n) "pcmpeqd %xmm" #n ", %xmm" #n "\n\t" \
    "pslld $" #n ", %xmm" #n "\n\t"
#define CHECK_XMM(n) "pcmpeqd %xmm0, %xmm0\n\t" "pslld $" #n ", %xmm0\n\t" \
    "pcmpeqb %xmm" #n ", %xmm0\n\t" "pmovmskb %xmm0, %eax\n\t" \
    "cmp $65535, %eax\n\t" "jne 1f\n\t"
#define RESTORE_XMM(n, offset) "movdqu " #offset "(%rsp), %xmm" #n "\n\t"
__asm__(
    ".text\n\t.globl register_call\n\t.def register_call; .scl 2; .type 32; .endef\n"
    ".seh_proc register_call\nregister_call:\n\t"
    "push %rbp\n\t.seh_pushreg %rbp\n\tpush %rbx\n\t.seh_pushreg %rbx\n\t"
    "push %rdi\n\t.seh_pushreg %rdi\n\tpush %rsi\n\t.seh_pushreg %rsi\n\t"
    "push %r12\n\t.seh_pushreg %r12\n\tpush %r13\n\t.seh_pushreg %r13\n\t"
    "push %r14\n\t.seh_pushreg %r14\n\tpush %r15\n\t.seh_pushreg %r15\n\t"
    /* 32-byte shadow space + 13 stack arguments, then aligned save area. */
    "sub $312, %rsp\n\t.seh_stackalloc 312\n\t"
    SAVE_XMM(6,144) ".seh_savexmm %xmm6, 144\n\t"
    SAVE_XMM(7,160) ".seh_savexmm %xmm7, 160\n\t"
    SAVE_XMM(8,176) ".seh_savexmm %xmm8, 176\n\t"
    SAVE_XMM(9,192) ".seh_savexmm %xmm9, 192\n\t"
    SAVE_XMM(10,208) ".seh_savexmm %xmm10, 208\n\t"
    SAVE_XMM(11,224) ".seh_savexmm %xmm11, 224\n\t"
    SAVE_XMM(12,240) ".seh_savexmm %xmm12, 240\n\t"
    SAVE_XMM(13,256) ".seh_savexmm %xmm13, 256\n\t"
    SAVE_XMM(14,272) ".seh_savexmm %xmm14, 272\n\t"
    SAVE_XMM(15,288) ".seh_savexmm %xmm15, 288\n\t.seh_endprologue\n\t"
    "mov %rcx, 304(%rsp)\n\t"
    "mov %rcx, %r10\n\t"
#define COPY_ARG(from, to) "mov " #from "(%r10), %rax\n\t" "mov %rax, " #to "(%rsp)\n\t"
    COPY_ARG(40,32) COPY_ARG(48,40) COPY_ARG(56,48) COPY_ARG(64,56)
    COPY_ARG(72,64) COPY_ARG(80,72) COPY_ARG(88,80) COPY_ARG(96,88)
    COPY_ARG(104,96) COPY_ARG(112,104) COPY_ARG(120,112) COPY_ARG(128,120)
    COPY_ARG(136,128)
#undef COPY_ARG
    "mov 0(%r10), %r11\n\t"
    "mov 8(%r10), %rcx\n\tmov 16(%r10), %rdx\n\t"
    "mov 24(%r10), %r8\n\tmov 32(%r10), %r9\n\t"
    "movabs $0x91a2b3c410203011, %rbx\n\tmovabs $0x92a2b3c410203022, %rbp\n\t"
    "movabs $0x93a2b3c410203033, %rdi\n\tmovabs $0x94a2b3c410203044, %rsi\n\t"
    "movabs $0x95a2b3c410203055, %r12\n\tmovabs $0x96a2b3c410203066, %r13\n\t"
    "movabs $0x97a2b3c410203077, %r14\n\tmovabs $0x98a2b3c410203088, %r15\n\t"
    LOAD_CANARY_XMM(6) LOAD_CANARY_XMM(7) LOAD_CANARY_XMM(8) LOAD_CANARY_XMM(9)
    LOAD_CANARY_XMM(10) LOAD_CANARY_XMM(11) LOAD_CANARY_XMM(12)
    LOAD_CANARY_XMM(13) LOAD_CANARY_XMM(14) LOAD_CANARY_XMM(15)
    "call *%r11\n\t"
    "mov 304(%rsp), %r10\n\tmov %eax, 144(%r10)\n\t"
    /* Positive controls inject corruption only after the real call returns. */
    "cmpl $1, 152(%r10)\n\tjne 3f\n\txor %ebx, %ebx\n3:\n\t"
    "cmpl $2, 152(%r10)\n\tjne 4f\n\tpxor %xmm10, %xmm10\n4:\n\t"
    "movabs $0x91a2b3c410203011, %rax\n\tcmp %rax, %rbx\n\tjne 1f\n\t"
    "movabs $0x92a2b3c410203022, %rax\n\tcmp %rax, %rbp\n\tjne 1f\n\t"
    "movabs $0x93a2b3c410203033, %rax\n\tcmp %rax, %rdi\n\tjne 1f\n\t"
    "movabs $0x94a2b3c410203044, %rax\n\tcmp %rax, %rsi\n\tjne 1f\n\t"
    "movabs $0x95a2b3c410203055, %rax\n\tcmp %rax, %r12\n\tjne 1f\n\t"
    "movabs $0x96a2b3c410203066, %rax\n\tcmp %rax, %r13\n\tjne 1f\n\t"
    "movabs $0x97a2b3c410203077, %rax\n\tcmp %rax, %r14\n\tjne 1f\n\t"
    "movabs $0x98a2b3c410203088, %rax\n\tcmp %rax, %r15\n\tjne 1f\n\t"
    CHECK_XMM(6) CHECK_XMM(7) CHECK_XMM(8) CHECK_XMM(9) CHECK_XMM(10)
    CHECK_XMM(11) CHECK_XMM(12) CHECK_XMM(13) CHECK_XMM(14) CHECK_XMM(15)
    "movl $1, 148(%r10)\n\tjmp 2f\n"
    "1:\n\tmovl $0, 148(%r10)\n"
    "2:\n\t"
    RESTORE_XMM(6,144) RESTORE_XMM(7,160) RESTORE_XMM(8,176) RESTORE_XMM(9,192)
    RESTORE_XMM(10,208) RESTORE_XMM(11,224) RESTORE_XMM(12,240) RESTORE_XMM(13,256)
    RESTORE_XMM(14,272) RESTORE_XMM(15,288)
    "add $312, %rsp\n\tpop %r15\n\tpop %r14\n\tpop %r13\n\tpop %r12\n\t"
    "pop %rsi\n\tpop %rdi\n\tpop %rbx\n\tpop %rbp\n\tret\n\t.seh_endproc\n\t"
);
#undef SAVE_XMM
#undef LOAD_CANARY_XMM
#undef CHECK_XMM
#undef RESTORE_XMM
#else
_Static_assert(offsetof(struct register_call, args) == 4 &&
               offsetof(struct register_call, result) == 72 &&
               offsetof(struct register_call, preserved) == 76 &&
               offsetof(struct register_call, inject) == 80, "x86 assembly layout");
__asm__(
    ".text\n\t.globl _register_call\n\t.def _register_call; .scl 2; .type 32; .endef\n"
    "_register_call:\n\t"
    "push %ebp\n\tpush %ebx\n\tpush %esi\n\tpush %edi\n\t"
    /* Eight locals also leave the 17-argument outgoing area 16-byte aligned. */
    "sub $8, %esp\n\tmov 28(%esp), %eax\n\tmov %eax, (%esp)\n\t"
    "push 68(%eax)\n\tpush 64(%eax)\n\tpush 60(%eax)\n\tpush 56(%eax)\n\t"
    "push 52(%eax)\n\tpush 48(%eax)\n\tpush 44(%eax)\n\tpush 40(%eax)\n\t"
    "push 36(%eax)\n\tpush 32(%eax)\n\tpush 28(%eax)\n\tpush 24(%eax)\n\t"
    "push 20(%eax)\n\tpush 16(%eax)\n\tpush 12(%eax)\n\tpush 8(%eax)\n\tpush 4(%eax)\n\t"
    "mov (%eax), %edx\n\t"
    "mov $0x10203011, %ebx\n\tmov $0x10203022, %ebp\n\t"
    "mov $0x10203033, %edi\n\tmov $0x10203044, %esi\n\t"
    "call *%edx\n\tadd $68, %esp\n\tmov (%esp), %edx\n\tmov %eax, 72(%edx)\n\t"
    "cmpl $1, 80(%edx)\n\tjne 3f\n\txor %ebx, %ebx\n3:\n\t"
    "cmp $0x10203011, %ebx\n\tjne 1f\n\t"
    "cmp $0x10203022, %ebp\n\tjne 1f\n\t"
    "cmp $0x10203033, %edi\n\tjne 1f\n\t"
    "cmp $0x10203044, %esi\n\tjne 1f\n\t"
    "movl $1, 76(%edx)\n\tjmp 2f\n"
    "1:\n\tmovl $0, 76(%edx)\n"
    "2:\n\tadd $8, %esp\n\tpop %edi\n\tpop %esi\n\tpop %ebx\n\tpop %ebp\n\tret\n\t"
);
#endif

static unsigned char source[320], original[320], arena[352];
static unsigned char **observed_dest;
static ULONG *observed_length, *observed_written;
static ULONG requested;
static unsigned int allocations, reallocations, frees;
static int fail_alloc;
static void *allocation_result;
static ULONG *length_guard, *written_guard;
static ULONG_PTR *dest_guard_before, *dest_guard_after;

static void fatal(const char *message)
{
    fprintf(stderr, "setup/probe failure: %s (last-error=%lu)\n", message, (unsigned long)GetLastError());
    fflush(NULL);
    ExitProcess(90);
}

static void *__cdecl allocate(size_t size)
{
    ++allocations;
    if (allocations != 1 || size != requested ||
        *observed_dest != (unsigned char *)(UINT_PTR)0x1234 ||
        (observed_length && *observed_length != LEN_A) ||
        (observed_written && *observed_written != LEN_B))
        fatal("allocator size/call count or output store before callback");
    SetLastError(CALLBACK_ERROR);
    return fail_alloc ? NULL : allocation_result;
}

static void *__cdecl reallocate(void *pointer, size_t size)
{
    (void)pointer;
    (void)size;
    ++reallocations;
    fatal("unexpected realloc callback");
    return NULL;
}

static void __cdecl release(void *pointer)
{
    (void)pointer;
    ++frees;
    fatal("unexpected free callback");
}

static void reset(unsigned char **dest, ULONG *length, ULONG *written, ULONG size, int failure)
{
    SIZE_T i;
    for (i = 0; i < sizeof(source); ++i) source[i] = (unsigned char)((i * 73u) ^ (i >> 1) ^ 0xa5u);
    source[0] = 0;
    source[1] = 0xff;
    memcpy(original, source, sizeof(source));
    memset(arena, 0xcd, sizeof(arena));
    *dest = (unsigned char *)(UINT_PTR)0x1234;
    *length = LEN_A;
    *written = LEN_B;
    observed_dest = dest;
    observed_length = length;
    observed_written = written;
    requested = size;
    fail_alloc = failure;
    allocation_result = arena + 16;
    allocations = reallocations = frees = 0;
}

/* Keeping this wrapper noinline and unoptimized makes the SP comparison surround
 * an actual indirect cdecl call, not a compiler's accumulated outgoing area.
 * MinGW GCC compiles this probe; Clang compiles the separate SEH caller. */
static __attribute__((noinline, optimize("O0"))) ULONG invoke(create_function function,
    const unsigned char *src, ULONG size, unsigned char **dest, ULONG *length,
    ULONG *written, unsigned short format, int ignored, int poison)
{
    volatile ULONG_PTR before, after;
    volatile ULONG_PTR guards[4] = {0x13579bdfu, UINTPTR_MAX, 0, 0x2468ace0u};
    ULONG result;
    READ_SP(before);
    SetLastError(INITIAL_ERROR);
    result = function(src, size, dest, length, written,
        ignored ? 0xffff : 0, ignored ? 0xffff : 0, format,
        ignored ? 0xffff : 0, ignored ? 0xffff : 0, ignored ? 0xffff : 0,
        ignored ? (const unsigned short *)(UINT_PTR)1 : NULL, ignored ? 0xffff : 0,
        poison ? NULL : allocate, ignored ? NULL : reallocate,
        ignored ? NULL : release, ignored ? (void *)(UINT_PTR)1 : NULL);
    READ_SP(after);
    if (before != after || guards[0] != 0x13579bdfu || guards[1] != UINTPTR_MAX ||
        guards[2] != 0 || guards[3] != 0x2468ace0u) fatal("cdecl stack/guards");
    if (length_guard[-1] != 0xdeadbeefu || length_guard[1] != 0xdeadbeefu ||
        written_guard[-1] != 0xdeadbeefu || written_guard[1] != 0xdeadbeefu ||
        *dest_guard_before != UINTPTR_MAX || *dest_guard_after != UINTPTR_MAX)
        fatal("raw pointer/32-bit ULONG output guards");
    return result;
}

static HMODULE load_module(const char *path)
{
    char actual[MAX_PATH];
    DWORD length;
    HMODULE module;
    if (strlen(path) < 3 || path[1] != ':' || path[2] != '\\' || strchr(path, '"'))
        fatal("DLL path must be absolute and unambiguous");
    module = LoadLibraryA(path);
    if (!module) fatal("LoadLibraryA");
    length = GetModuleFileNameA(module, actual, sizeof(actual));
    if (!length || length >= sizeof(actual) || _stricmp(path, actual)) fatal("wrong loaded DLL path");
    fprintf(stderr, "loaded module: %s\n", actual);
    fflush(stderr);
    return module;
}

static void *image_rva(HMODULE module, DWORD rva, SIZE_T bytes)
{
    BYTE *base = (BYTE *)module;
    IMAGE_DOS_HEADER *dos = (IMAGE_DOS_HEADER *)base;
    IMAGE_NT_HEADERS *nt;
    DWORD size;
    if (dos->e_magic != IMAGE_DOS_SIGNATURE || dos->e_lfanew < 0 || dos->e_lfanew > 0x100000)
        fatal("invalid loaded DOS header");
    nt = (IMAGE_NT_HEADERS *)(base + dos->e_lfanew);
    if (nt->Signature != IMAGE_NT_SIGNATURE) fatal("invalid PE header");
#ifdef _WIN64
    if (nt->FileHeader.Machine != IMAGE_FILE_MACHINE_AMD64 || nt->OptionalHeader.Magic != IMAGE_NT_OPTIONAL_HDR64_MAGIC)
#else
    if (nt->FileHeader.Machine != IMAGE_FILE_MACHINE_I386 || nt->OptionalHeader.Magic != IMAGE_NT_OPTIONAL_HDR32_MAGIC)
#endif
        fatal("wrong loaded architecture");
    size = nt->OptionalHeader.SizeOfImage;
    if (!rva || rva >= size || bytes > size - rva) fatal("RVA outside image");
    return base + rva;
}

static void audit_exports(HMODULE module)
{
    BYTE *base = (BYTE *)module;
    IMAGE_DOS_HEADER *dos = (IMAGE_DOS_HEADER *)base;
    IMAGE_NT_HEADERS *nt;
    IMAGE_DATA_DIRECTORY data;
    IMAGE_EXPORT_DIRECTORY *table;
    DWORD *names, *functions;
    WORD *ordinals;
    SIZE_T i;
    static const char *exports[] = {"CreateFontPackage", "MergeFontPackage"};
    static const char *missing[] = {"createfontpackage", "mergefontpackage", "_CreateFontPackage",
        "CreateFontPackage@68", "_CreateFontPackage@68", "MergeFontPackage@0", "NoSuchExport"};
    static const WORD absent[] = {0, 3, 65535};
    (void)image_rva(module, 1, 1);
    nt = (IMAGE_NT_HEADERS *)(base + dos->e_lfanew);
    data = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXPORT];
    table = image_rva(module, data.VirtualAddress, sizeof(*table));
    if (table->Base != 1 || table->NumberOfFunctions != 2 || table->NumberOfNames != 2)
        fatal("expected exactly two named exports, ordinals 1..2");
    names = image_rva(module, table->AddressOfNames, 2 * sizeof(*names));
    functions = image_rva(module, table->AddressOfFunctions, 2 * sizeof(*functions));
    ordinals = image_rva(module, table->AddressOfNameOrdinals, 2 * sizeof(*ordinals));
    printf("pe base=1 functions=2 names=2 forwarders=0\n");
    for (i = 0; i < COUNT(exports); ++i)
    {
        FARPROC named, ordinal;
        const char *name = image_rva(module, names[i], strlen(exports[i]) + 1);
        if (ordinals[i] != i || strcmp(name, exports[i]) || !functions[i] ||
            (functions[i] >= data.VirtualAddress && functions[i] - data.VirtualAddress < data.Size))
            fatal("wrong export name/ordinal, hole or forwarder");
        (void)image_rva(module, functions[i], 1);
        named = GetProcAddress(module, exports[i]);
        ordinal = GetProcAddress(module, MAKEINTRESOURCEA(i + 1));
        if (!named || named != ordinal || (ULONG_PTR)named != (ULONG_PTR)module + functions[i])
            fatal("name/ordinal/RVA disagree");
        printf("export ordinal=%u name=%s named=1 ordinal_present=1 same=1\n", (unsigned int)i + 1, exports[i]);
    }
    for (i = 0; i < COUNT(missing); ++i)
    {
        if (GetProcAddress(module, missing[i])) fatal("unexpected export alias");
        printf("missing name=%s absent=1\n", missing[i]);
    }
    for (i = 0; i < COUNT(absent); ++i)
    {
        if (GetProcAddress(module, MAKEINTRESOURCEA(absent[i]))) fatal("unexpected export ordinal");
        printf("missing ordinal=%u absent=1\n", (unsigned int)absent[i]);
    }
}

static void check_arena(const unsigned char *expected)
{
    if (memcmp(arena, expected, sizeof(arena))) fatal("raw destination bytes or guards changed");
    if (memcmp(source, original, sizeof(source))) fatal("source buffer changed");
}

static void probe_create(create_function function, const char *mode)
{
    static const unsigned short invalid[] = {1, 2, 0xffff};
    static const ULONG failed_sizes[] = {0, 1, 17, 257, 0xffffffff};
    static const ULONG sizes[] = {0, 1, 2, 3, 7, 16, 257};
    struct { ULONG_PTR before; unsigned char *value; ULONG_PTR after; }
        destination = {UINTPTR_MAX, NULL, UINTPTR_MAX};
    ULONG length_words[3] = {0xdeadbeefu, 0, 0xdeadbeefu};
    ULONG written_words[3] = {0xdeadbeefu, 0, 0xdeadbeefu};
    unsigned char expected[sizeof(arena)];
    ULONG result;
    SIZE_T i;
    int ignored, poison;
#define dest destination.value
#define length length_words[1]
#define written written_words[1]
    length_guard = &length;
    written_guard = &written;
    dest_guard_before = &destination.before;
    dest_guard_after = &destination.after;
    for (i = 0; i < COUNT(invalid); ++i)
        for (poison = 0; poison < 2; ++poison)
        {
            reset(&dest, &length, &written, 257, 0);
            result = invoke(function, (const unsigned char *)(UINT_PTR)1, 0xffffffff,
                poison ? (unsigned char **)(UINT_PTR)1 : &dest,
                poison ? (ULONG *)(UINT_PTR)1 : &length,
                poison ? (ULONG *)(UINT_PTR)1 : &written, invalid[i], 1, poison);
            if (result != 1000 || dest != (unsigned char *)(UINT_PTR)0x1234 || length != LEN_A ||
                written != LEN_B || allocations || reallocations || frees || GetLastError() != INITIAL_ERROR)
                fatal("invalid format must return 1000 without touching outputs/callbacks/last-error");
            memset(expected, 0xcd, sizeof(expected));
            check_arena(expected);
            printf("invalid via=%s format=%u poison=%d result=1000 untouched=1 callbacks=0 error=12345678 stack=1\n",
                mode, invalid[i], poison);
        }
    for (i = 0; i < COUNT(failed_sizes); ++i)
    {
        reset(&dest, &length, &written, failed_sizes[i], 1);
        result = invoke(function, NULL, failed_sizes[i], &dest, &length, &written, 0, 1, 0);
        if (result != 1005 || dest || length != LEN_A || written != LEN_B || allocations != 1 ||
            reallocations || frees || GetLastError() != CALLBACK_ERROR) fatal("allocation failure output/callback contract");
        memset(expected, 0xcd, sizeof(expected));
        check_arena(expected);
        printf("failure via=%s size=%lu result=1005 dest=null lengths=untouched alloc=1 realloc=0 free=0 error=43504650 stack=1\n",
            mode, (unsigned long)failed_sizes[i]);
    }
    reset(&dest, &length, &written, 17, 1);
    observed_length = observed_written = NULL;
    result = invoke(function, NULL, 17, &dest, NULL, NULL, 0, 0, 0);
    if (result != 1005 || dest || allocations != 1 || GetLastError() != CALLBACK_ERROR)
        fatal("failure must not dereference null length outputs");
    printf("failure-null via=%s result=1005 dest=null alloc=1 error=43504650 stack=1\n", mode);
    for (i = 0; i < COUNT(sizes); ++i)
        for (ignored = 0; ignored < 2; ++ignored)
        {
            reset(&dest, &length, &written, sizes[i], 0);
            result = invoke(function, source, sizes[i], &dest, &length, &written, 0, ignored, 0);
            if (result || dest != allocation_result || length != sizes[i] || written != sizes[i] ||
                allocations != 1 || reallocations || frees || GetLastError() != CALLBACK_ERROR)
                fatal("success output/length/callback/last-error contract");
            memset(expected, 0xcd, sizeof(expected));
            memcpy(expected + 16, original, sizes[i]);
            check_arena(expected);
            printf("copy via=%s size=%lu ignored=%d result=0 pointer=1 bytes=1 guards=1 source=1 lengths=%lu alloc=1 realloc=0 free=0 error=43504650 stack=1\n",
                mode, (unsigned long)sizes[i], ignored, (unsigned long)sizes[i]);
        }
    /* Read a pointer object's representation through unsigned char, legally:
     * the bytes copied must be the newly allocated pointer, not the sentinel. */
    {
        unsigned char *expected_pointer;
        reset(&dest, &length, &written, sizeof(dest), 0);
        result = invoke(function, (const unsigned char *)&dest, sizeof(dest), &dest,
                        &length, &written, 0, 1, 0);
        expected_pointer = allocation_result;
        memset(expected, 0xcd, sizeof(expected));
        memcpy(expected + 16, &expected_pointer, sizeof(expected_pointer));
        if (result || dest != expected_pointer || length != sizeof(dest) || written != sizeof(dest) ||
            allocations != 1 || GetLastError() != CALLBACK_ERROR) fatal("destination store must precede source read");
        check_arena(expected);
        printf("alias via=%s kind=source-dest-slot result=0 pointer_bytes=%u dest_before_copy=1 callback_before_dest=1 stack=1\n",
            mode, (unsigned int)sizeof(dest));
    }
    /* Legal aliases only: ULONG/ULONG, and unsigned-char access to an actual
     * ULONG array. No overlapping memcpy, type punning or guessed pointer bits. */
    reset(&dest, &length, &written, 7, 0);
    observed_written = NULL;
    result = invoke(function, source, 7, &dest, &length, &length, 0, 0, 0);
    if (result || length != 7 || written != LEN_B || dest != allocation_result || allocations != 1 ||
        GetLastError() != CALLBACK_ERROR) fatal("shared length output alias");
    memset(expected, 0xcd, sizeof(expected));
    memcpy(expected + 16, original, 7);
    check_arena(expected);
    printf("alias via=%s kind=shared-lengths result=0 copy_before_lengths=1 callback_before_dest=1 stack=1\n", mode);
    {
        ULONG words[8], saved[8], wanted[8];
        for (i = 0; i < COUNT(words); ++i) words[i] = 0xa0b0c000u + (ULONG)i;
        memcpy(saved, words, sizeof(words));
        reset(&dest, &length, &written, sizeof(words), 0);
        allocation_result = words;
        observed_length = observed_written = NULL;
        result = invoke(function, source, sizeof(words), &dest, words + 1, words + 2, 0, 1, 0);
        memcpy(wanted, original, sizeof(wanted));
        wanted[1] = wanted[2] = sizeof(words);
        if (result || dest != (unsigned char *)words || memcmp(words, wanted, sizeof(words)) ||
            allocations != 1 || GetLastError() != CALLBACK_ERROR) fatal("copy must precede both length stores");
        printf("alias via=%s kind=destination-lengths result=0 copy_before_lengths=1 callback_before_dest=1 stack=1\n", mode);
        memcpy(words, saved, sizeof(words));
        reset(&dest, &length, &written, sizeof(words), 0);
        observed_length = observed_written = NULL;
        result = invoke(function, (const unsigned char *)words, sizeof(words), &dest, words + 1, words + 2, 0, 0, 0);
        /* Compare copied pre-store source, then the source's post-store words. */
        memcpy(wanted, saved, sizeof(wanted));
        saved[1] = saved[2] = sizeof(words);
        if (result || dest != allocation_result || memcmp(arena + 16, wanted, sizeof(wanted)) ||
            memcmp(words, saved, sizeof(words)) ||
            allocations != 1 || GetLastError() != CALLBACK_ERROR) fatal("source alias copy/store ordering");
        printf("alias via=%s kind=source-lengths result=0 copy_before_lengths=1 callback_before_dest=1 stack=1\n", mode);
    }
    {
        struct register_call call;
        volatile ULONG_PTR before, after;
        memset(&call, 0, sizeof(call));
        reset(&dest, &length, &written, 17, 0);
        call.function = function;
        call.args[0] = (ULONG_PTR)source;
        call.args[1] = 17;
        call.args[2] = (ULONG_PTR)&dest;
        call.args[3] = (ULONG_PTR)&length;
        call.args[4] = (ULONG_PTR)&written;
        call.args[5] = call.args[6] = 0xffff;
        call.args[7] = 0;
        call.args[8] = call.args[9] = call.args[10] = 0xffff;
        call.args[11] = 1;
        call.args[12] = 0xffff;
        call.args[13] = (ULONG_PTR)allocate;
        call.args[14] = (ULONG_PTR)reallocate;
        call.args[15] = (ULONG_PTR)release;
        call.args[16] = 1;
        call.result = 0xffffffff;
        call.preserved = 0xffffffff;
        SetLastError(INITIAL_ERROR);
        READ_SP(before);
        register_call(&call);
        READ_SP(after);
        if (before != after || call.result || call.preserved != 1 || dest != allocation_result ||
            length != 17 || written != 17 || allocations != 1 || reallocations || frees ||
            GetLastError() != CALLBACK_ERROR || length_words[0] != 0xdeadbeefu ||
            length_words[2] != 0xdeadbeefu || written_words[0] != 0xdeadbeefu ||
            written_words[2] != 0xdeadbeefu || destination.before != UINTPTR_MAX ||
            destination.after != UINTPTR_MAX) fatal("nonvolatile register/stack/result/callback contract");
        memset(expected, 0xcd, sizeof(expected));
        memcpy(expected + 16, original, 17);
        check_arena(expected);
#ifdef _WIN64
        printf("registers via=%s gpr=8 xmm=10 result=0 copy=1 lengths=1 stack=1 callbacks=1 error=43504650\n", mode);
#else
        printf("registers via=%s gpr=4 xmm=0 result=0 copy=1 lengths=1 stack=1 callbacks=1 error=43504650\n", mode);
#endif
        /* Exercise the detector itself: deliberately damage one saved GPR,
         * and on x64 one XMM register, after Create has returned. The assembly
         * trampoline must report the injected mismatch while restoring its
         * own caller's original registers and returning normally. */
        for (i = 1; i <=
#ifdef _WIN64
             2
#else
             1
#endif
             ; ++i)
        {
            reset(&dest, &length, &written, 17, 0);
            call.inject = (ULONG)i;
            call.preserved = 0xffffffff;
            call.result = 0xffffffff;
            SetLastError(INITIAL_ERROR);
            READ_SP(before);
            register_call(&call);
            READ_SP(after);
            if (before != after || call.result || call.preserved != 0 || dest != allocation_result ||
                length != 17 || written != 17 || allocations != 1 || reallocations || frees ||
                GetLastError() != CALLBACK_ERROR || length_words[0] != 0xdeadbeefu ||
                length_words[2] != 0xdeadbeefu || written_words[0] != 0xdeadbeefu ||
                written_words[2] != 0xdeadbeefu || destination.before != UINTPTR_MAX ||
                destination.after != UINTPTR_MAX) fatal("register detector missed injected corruption");
            memset(expected, 0xcd, sizeof(expected));
            memcpy(expected + 16, original, 17);
            check_arena(expected);
        }
#ifdef _WIN64
        printf("register-controls via=%s gpr_rejected=1 xmm_rejected=1 stack=1\n", mode);
#else
        printf("register-controls via=%s gpr_rejected=1 xmm_rejected=na stack=1\n", mode);
#endif
    }
}

#undef dest
#undef length
#undef written

int main(int argc, char **argv)
{
    HMODULE module;
    FARPROC proc;
    create_function function;
    SIZE_T i;
    static const char *modes[] = {"name", "ordinal"};
    SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX);
    if (argc != 2) fatal("usage: probe absolute-DLL-path");
    module = load_module(argv[1]);
    audit_exports(module);
    for (i = 0; i < COUNT(modes); ++i)
    {
        proc = GetProcAddress(module, i ? MAKEINTRESOURCEA(1) : "CreateFontPackage");
        if (!proc || sizeof(proc) != sizeof(function)) fatal("CreateFontPackage lookup");
        memcpy(&function, &proc, sizeof(function));
        probe_create(function, modes[i]);
    }
    if (!FreeLibrary(module)) fatal("FreeLibrary");
    /* Legacy completion counters cover the 60 baseline calls; the register
     * rows above add four x86 or six x64 successful calls. */
    printf("complete exports=2 invalid=12 failures=12 copies=28 aliases=8 calls=60\n");
    return 0;
}
