/* Wine 11.22 kernelbase/version.c:1002-1013 and ntdll/wcstring.c:138-147.
 * Only complete, bounded PE text blocks and well-formed UTF-16 are queried.
 * setlocale belongs to this executable's linked CRT; no CRT DLL is loaded or
 * selected dynamically. The result under test is always VerQueryValueW. */
#include <windows.h>
#include <winver.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define CAPACITY 512
#define COUNT(a) (sizeof(a) / sizeof((a)[0]))

_Static_assert(sizeof(WCHAR) == 2, "Windows UTF-16 required");
_Static_assert(sizeof(VS_FIXEDFILEINFO) == 52, "fixed version header size");

struct key_case {
    const char *label;
    const WCHAR *left;
    const WCHAR *right;
};

static const struct key_case cases[] = {
    {"ascii_i", L"I", L"i"},
    {"exact_nonascii", L"\x00c4", L"\x00c4"},
    {"mixed_ascii", L"Pre\x00c4" L"Fix", L"pRE\x00c4" L"fIX"},
    {"mixed_nonascii", L"Pre\x00c4" L"Fix", L"pRE\x00e4" L"fIX"},
    {"latin", L"\x00c4", L"\x00e4"},
    {"sigma", L"\x03a3", L"\x03c3"},
    {"sigma_final", L"\x03a3", L"\x03c2"},
    {"lower_sigma_final", L"\x03c3", L"\x03c2"},
    {"turkish_dotless", L"I", L"\x0131"},
    {"turkish_dotted", L"\x0130", L"i"},
    {"turkish_expansion", L"\x0130", L"i\x0307"},
    {"kelvin_upper", L"\x212a", L"K"},
    {"kelvin_lower", L"\x212a", L"k"},
    {"cyrillic_ya", L"\x042f", L"\x044f"},
    {"cyrillic_yo", L"\x0401", L"\x0451"},
    {"normalization", L"\x00c4", L"A\x0308"},
    {"prefix", L"\x00c4x", L"\x00c4"},
    {"surrogate_exact", L"\xd801\xdc00", L"\xd801\xdc00"},
    {"surrogate_unequal", L"\xd801\xdc00", L"\xd801\xdc28"}
};

static void require(int condition)
{
    if (!condition) {
        fputs("invalid fixture or out-of-bounds native result\n", stderr);
        exit(2);
    }
}

static void put_word(BYTE *buffer, size_t offset, WORD value)
{
    require(offset <= CAPACITY - sizeof(value));
    memcpy(buffer + offset, &value, sizeof(value));
}

static size_t begin_node(BYTE *buffer, size_t *offset, const WCHAR *key,
                         WORD value_length, WORD type)
{
    size_t start = *offset;
    size_t key_bytes = ((size_t)lstrlenW(key) + 1) * sizeof(WCHAR);
    require(start <= CAPACITY && 6 + key_bytes <= CAPACITY - start);
    put_word(buffer, start, 0);
    put_word(buffer, start + 2, value_length);
    put_word(buffer, start + 4, type);
    memcpy(buffer + start + 6, key, key_bytes);
    *offset = start + ((6 + key_bytes + 3) & ~(size_t)3);
    require(*offset <= CAPACITY);
    return start;
}

static void append(BYTE *buffer, size_t *offset, const void *data, size_t size)
{
    require(*offset <= CAPACITY && size <= CAPACITY - *offset);
    memcpy(buffer + *offset, data, size);
    *offset += size;
}

static void end_node(BYTE *buffer, size_t start, size_t end)
{
    require(end >= start && end <= CAPACITY);
    put_word(buffer, start, (WORD)(end - start));
}

static void print_hex(const void *data, size_t length)
{
    const BYTE *bytes = data;
    size_t i;
    for (i = 0; i < length; ++i) printf("%02x", (unsigned int)bytes[i]);
}

static void run_case(size_t index, int reverse)
{
    union { DWORD alignment; BYTE bytes[CAPACITY]; } storage = {0};
    BYTE snapshot[CAPACITY];
    BYTE *buffer = storage.bytes;
    VS_FIXEDFILEINFO fixed = {0};
    const struct key_case *test = &cases[index];
    const WCHAR *key = reverse ? test->right : test->left;
    const WCHAR *wanted = reverse ? test->left : test->right;
    const WCHAR decoy[] = {'N', 0};
    WCHAR value[] = {'V', (WCHAR)('0' + index / 10), (WCHAR)('0' + index % 10),
                     (WCHAR)(reverse ? 'R' : 'F'), 0x03a9, 0};
    WCHAR path[128] = L"\\sTrInGfIlEiNfO\\040904b0\\";
    size_t offset = 0, root, group, table, leaf, prefix, wanted_units;
    LPVOID result = NULL;
    UINT length = 0xdeadbeef;
    BOOL ok;
    size_t result_offset = 0, result_bytes = 0;

    memset(buffer, 0, CAPACITY);
    root = begin_node(buffer, &offset, L"VS_VERSION_INFO", sizeof(fixed), 0);
    fixed.dwSignature = VS_FFI_SIGNATURE;
    fixed.dwStrucVersion = VS_FFI_STRUCVERSION;
    append(buffer, &offset, &fixed, sizeof(fixed));
    group = begin_node(buffer, &offset, L"StringFileInfo", 0, 1);
    table = begin_node(buffer, &offset, L"040904B0", 0, 1);
    leaf = begin_node(buffer, &offset, L"Unrelated", (WORD)COUNT(decoy), 1);
    append(buffer, &offset, decoy, sizeof(decoy));
    end_node(buffer, leaf, offset);
    leaf = begin_node(buffer, &offset, key, (WORD)COUNT(value), 1);
    append(buffer, &offset, value, sizeof(value));
    end_node(buffer, leaf, offset);
    end_node(buffer, table, offset);
    end_node(buffer, group, offset);
    end_node(buffer, root, offset);
    memcpy(snapshot, buffer, offset);

    prefix = (size_t)lstrlenW(path);
    wanted_units = (size_t)lstrlenW(wanted);
    require(prefix + wanted_units + 1 <= COUNT(path));
    memcpy(path + prefix, wanted, (wanted_units + 1) * sizeof(WCHAR));
    ok = VerQueryValueW(buffer, path, &result, &length);
    require(memcmp(snapshot, buffer, offset) == 0);
    if (ok) {
        uintptr_t base = (uintptr_t)buffer;
        uintptr_t address = (uintptr_t)result;
        result_bytes = (size_t)length * sizeof(WCHAR);
        require(address >= base && address - base <= offset);
        result_offset = (size_t)(address - base);
        require(result_bytes <= offset - result_offset);
    }

    printf("case=%s direction=%s ok=%d len=%u offset=", test->label,
           reverse ? "reverse" : "forward", !!ok, length);
    if (ok) printf("%zu", result_offset);
    else putchar('-');
    printf(" data=");
    if (ok) print_hex(result, result_bytes);
    else putchar('-');
    printf(" block=");
    print_hex(snapshot, offset);
    printf(" path=");
    print_hex(path, (prefix + wanted_units + 1) * sizeof(WCHAR));
    putchar('\n');
}

static void run_phase(const char *phase, const char *requested_locale)
{
    const char *locale = setlocale(LC_ALL, requested_locale);
    size_t i;
    require(locale != NULL && *locale != '\0');
    printf("phase=%s locale=", phase);
    print_hex(locale, strlen(locale));
    putchar('\n');
    for (i = 0; i < COUNT(cases); ++i) {
        run_case(i, 0);
        run_case(i, 1);
    }
}

int main(void)
{
    typedef const char *(__cdecl *wine_version_fn)(void);
    FARPROC symbol = GetProcAddress(GetModuleHandleW(L"ntdll.dll"), "wine_get_version");
    wine_version_fn wine_version;
    _Static_assert(sizeof(symbol) == sizeof(wine_version), "Windows function pointer size");
    require(symbol != NULL);
    memcpy(&wine_version, &symbol, sizeof(wine_version));
    require(strcmp(wine_version(), "11.22") == 0);
    printf("oracle_version=wine-%s\n", wine_version());
    run_phase("startup", NULL);
    run_phase("process-default", "");
    run_phase("C", "C");
    return 0;
}
