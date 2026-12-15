/* Wine 11.22 dlls/kernelbase/version.c:1207-1219 bounds NE-to-wide
 * conversion by the scratch capacity, even after a successful lookup. */
#include <windows.h>
#include <winver.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

static void put_word(BYTE *buffer, size_t offset, WORD value)
{
    memcpy(buffer + offset, &value, sizeof(value));
}

static size_t begin_node(BYTE *buffer, size_t *offset, const char *key, WORD value_length)
{
    size_t start = *offset;
    size_t key_length = strlen(key) + 1;

    put_word(buffer, start, 0);
    put_word(buffer, start + 2, value_length);
    memcpy(buffer + start + 4, key, key_length);
    *offset = start + ((4 + key_length + 3) & ~(size_t)3);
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

static int run_case(WORD value_length)
{
    static const char path_a[] = "\\StringFileInfo\\040904E4\\FileDescription";
    static const WCHAR path_w[] = L"\\StringFileInfo\\040904E4\\FileDescription";
    BYTE resource[512] = {0};
    VS_FIXEDFILEINFO fixed = {0};
    size_t offset = 0, root, group, table, leaf, value_offset;
    BYTE *buffer;
    LPVOID a_value = NULL, w_value = NULL;
    UINT a_length = 0, w_length = 0;
    BOOL a_ok, w_ok;
    DWORD allocation, capacity, w_error;
    uintptr_t buffer_start, buffer_end, a_address, w_address;

    root = begin_node(resource, &offset, "VS_VERSION_INFO", sizeof(fixed));
    fixed.dwSignature = VS_FFI_SIGNATURE;
    fixed.dwStrucVersion = VS_FFI_STRUCVERSION;
    memcpy(resource + offset, &fixed, sizeof(fixed));
    offset += sizeof(fixed);
    group = begin_node(resource, &offset, "StringFileInfo", 0);
    table = begin_node(resource, &offset, "040904E4", 0);
    leaf = begin_node(resource, &offset, "FileDescription", value_length);
    value_offset = offset;
    memset(resource + offset, 'A', value_length - 1);
    offset += value_length;
    resource[offset - 1] = 0;
    end_node(resource, leaf, offset);
    end_node(resource, table, offset);
    end_node(resource, group, offset);
    end_node(resource, root, offset);

    allocation = (DWORD)((offset - sizeof(fixed)) * 4);
    capacity = (allocation - (DWORD)offset) / sizeof(WCHAR) - (DWORD)value_offset;
    buffer = HeapAlloc(GetProcessHeap(), 0, allocation);
    if (!buffer) return 0;
    memset(buffer, 0xa5, allocation);
    memcpy(buffer, resource, offset);

    a_ok = VerQueryValueA(buffer, path_a, &a_value, &a_length);
    SetLastError(0xdeadbeef);
    w_ok = VerQueryValueW(buffer, path_w, &w_value, &w_length);
    w_error = GetLastError();

    buffer_start = (uintptr_t)buffer;
    buffer_end = buffer_start + allocation;
    a_address = (uintptr_t)a_value;
    w_address = (uintptr_t)w_value;
    if (!a_ok || !w_ok || a_address < buffer_start || a_address > buffer_end ||
        a_length > buffer_end - a_address || w_address < buffer_start ||
        w_address > buffer_end || w_length > (buffer_end - w_address) / sizeof(WCHAR))
    {
        fprintf(stderr, "unexpected lookup or pointer bounds for case %u\n", value_length);
        HeapFree(GetProcessHeap(), 0, buffer);
        return 0;
    }

    printf("case=%u root=%zu size=%lu capacity=%lu a_ok=%d a_len=%u w_ok=%d w_len=%u w_error=%lu w_offset=%zu block=",
           value_length, offset, (unsigned long)allocation, (unsigned long)capacity,
           a_ok, a_length, w_ok, w_length, (unsigned long)w_error,
           (size_t)(w_address - buffer_start));
    print_hex(resource, offset);
    printf(" a_bytes=");
    print_hex(a_value, a_length);
    printf(" w_bytes=");
    print_hex(w_value, w_length * sizeof(WCHAR));
    putchar('\n');
    HeapFree(GetProcessHeap(), 0, buffer);
    return 1;
}

int main(void)
{
    static const WORD lengths[] = {32, 78, 80, 82};
    size_t i;

    for (i = 0; i < sizeof(lengths) / sizeof(lengths[0]); ++i)
        if (!run_case(lengths[i])) return 1;
    return 0;
}
