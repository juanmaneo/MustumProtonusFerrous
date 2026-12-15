/* Wine 11.22 dlls/kernelbase/version.c:1154-1164.
 * The launcher embeds a UTF-8 activeCodePage manifest; GetACP is still reported.
 * Each valid PE version resource has exactly 2*wLength+4 caller bytes, with
 * external canaries. Only successful, bounded output ranges are inspected. */
#include <windows.h>
#include <winver.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

static void put_word(BYTE *buffer, size_t offset, WORD value)
{
    memcpy(buffer + offset, &value, sizeof(value));
}

static size_t begin_node(BYTE *buffer, size_t *offset, const WCHAR *key,
                         WORD value_length, WORD type)
{
    size_t start = *offset;
    size_t key_bytes = ((size_t)lstrlenW(key) + 1) * sizeof(WCHAR);

    put_word(buffer, start, 0);
    put_word(buffer, start + 2, value_length);
    put_word(buffer, start + 4, type);
    memcpy(buffer + start + 6, key, key_bytes);
    *offset = start + ((6 + key_bytes + 3) & ~(size_t)3);
    return start;
}

static void end_node(BYTE *buffer, size_t start, size_t end)
{
    put_word(buffer, start, (WORD)(end - start));
}

static void print_hex(const BYTE *bytes, size_t length)
{
    size_t i;

    for (i = 0; i < length; ++i) printf("%02x", bytes[i]);
}

static int in_buffer(const BYTE *buffer, size_t size, const void *pointer, size_t length)
{
    uintptr_t start = (uintptr_t)buffer;
    uintptr_t end = start + size;
    uintptr_t address = (uintptr_t)pointer;

    return address >= start && address <= end && length <= end - address;
}

static int run_case(const char *label, const WCHAR *value, WORD units)
{
    static const WCHAR path_w[] = L"\\StringFileInfo\\040904E4\\FileDescription";
    static const char path_a[] = "\\StringFileInfo\\040904E4\\FileDescription";
    BYTE resource[512] = {0};
    VS_FIXEDFILEINFO fixed = {0};
    size_t offset = 0, root, group, table, leaf, size, i;
    BYTE *storage, *buffer;
    LPVOID wide_value = NULL, ansi_value = NULL, root_value = NULL;
    UINT wide_length = 0, ansi_length = 0, root_length = 0;
    BOOL wide_ok, ansi_ok, root_ok;
    DWORD error;
    char reference[32];
    int needed;
    size_t position;

    root = begin_node(resource, &offset, L"VS_VERSION_INFO", sizeof(fixed), 0);
    fixed.dwSignature = VS_FFI_SIGNATURE;
    fixed.dwStrucVersion = VS_FFI_STRUCVERSION;
    memcpy(resource + offset, &fixed, sizeof(fixed));
    offset += sizeof(fixed);
    group = begin_node(resource, &offset, L"StringFileInfo", 0, 1);
    table = begin_node(resource, &offset, L"040904E4", 0, 1);
    leaf = begin_node(resource, &offset, L"FileDescription", units, 1);
    memcpy(resource + offset, value, units * sizeof(WCHAR));
    offset += units * sizeof(WCHAR);
    end_node(resource, leaf, offset);
    end_node(resource, table, offset);
    end_node(resource, group, offset);
    end_node(resource, root, offset);

    size = 2 * offset + 4;
    storage = HeapAlloc(GetProcessHeap(), 0, size + 32);
    if (!storage) return 0;
    memset(storage, 0xcc, size + 32);
    buffer = storage + 16;
    memset(buffer, 0xa5, size);
    memcpy(buffer, resource, offset);
    memcpy(buffer + offset, "FE2X", 4);

    needed = WideCharToMultiByte(CP_ACP, 0, value, units, reference, sizeof(reference), NULL, NULL);
    wide_ok = VerQueryValueW(buffer, path_w, &wide_value, &wide_length);
    root_ok = VerQueryValueA(buffer, "\\", &root_value, &root_length);
    SetLastError(0xdeadbeef);
    ansi_ok = VerQueryValueA(buffer, path_a, &ansi_value, &ansi_length);
    error = GetLastError();
    if (!needed || !wide_ok || !root_ok || !ansi_ok ||
        !in_buffer(buffer, size, wide_value, wide_length * sizeof(WCHAR)) ||
        !in_buffer(buffer, size, root_value, root_length) ||
        !in_buffer(buffer, size, ansi_value, ansi_length))
    {
        fprintf(stderr, "unexpected conversion, lookup or output bounds: %s\n", label);
        HeapFree(GetProcessHeap(), 0, storage);
        return 0;
    }
    for (i = 0; i < 16; ++i)
    {
        if (storage[i] != 0xcc || storage[16 + size + i] != 0xcc)
        {
            fprintf(stderr, "caller buffer guard changed: %s\n", label);
            HeapFree(GetProcessHeap(), 0, storage);
            return 0;
        }
    }
    position = (size_t)((const BYTE *)wide_value - buffer);
    printf("case=%s acp=%u root=%zu size=%zu units=%u needed=%d capacity=%zu ok=%d len=%u error=%lu offset=%zu w_len=%u w_offset=%zu root_len=%u root_offset=%zu guards=1 block=",
           label, GetACP(), offset, size, units, needed, offset - position,
           ansi_ok, ansi_length, (unsigned long)error,
           (size_t)((const BYTE *)ansi_value - buffer), wide_length, position,
           root_length, (size_t)((const BYTE *)root_value - buffer));
    print_hex(resource, offset);
    printf(" reference=");
    print_hex((const BYTE *)reference, (size_t)needed);
    printf(" data=");
    print_hex(ansi_value, ansi_length);
    putchar('\n');
    HeapFree(GetProcessHeap(), 0, storage);
    return 1;
}

int main(void)
{
    static const WCHAR short_value[] = {0x4e00, 0x4e00, 0};
    static const WCHAR exact_value[] = {0x4e00, 0x4e00, 'A', 0};
    static const WCHAR spare_value[] = {0x4e00, 0x4e00, 'A', 'A', 0};
    static const WCHAR ascii_value[] = {'A', 'B', 0};

    if (!run_case("short", short_value, 3) ||
        !run_case("exact", exact_value, 4) ||
        !run_case("spare", spare_value, 5) ||
        !run_case("ascii", ascii_value, 3)) return 1;
    return 0;
}
