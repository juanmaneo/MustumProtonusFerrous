/* Live oracle probe for VerQueryValueW over a 16-bit NE version block.
 *
 * The block is the same 48-byte layout the Rust tests build:
 *   VS_VERSION_INFO -> Group -> Name = "AB\0".
 * Wine converts the value to wide characters (including the terminating NUL)
 * for this path, so the probe prints the returned length and code units. */
#include <windows.h>
#include <stdio.h>
#include <winver.h>

static const BYTE block[48] = {
    48, 0, 0, 0,
    'V', 'S', '_', 'V', 'E', 'R', 'S', 'I', 'O', 'N', '_', 'I', 'N', 'F', 'O', 0,
    28, 0, 0, 0,
    'G', 'r', 'o', 'u', 'p', 0, 0, 0,
    16, 0, 3, 0,
    'N', 'a', 'm', 'e', 0, 0, 0, 0,
    'A', 'B', 0, 0
};

int main(void)
{
    /* VerQueryValueW writes the converted value into scratch space at
     * pBlock + wLength + pos, so the block must be writable and padded. */
    BYTE buffer[256];
    LPVOID ptr = NULL;
    UINT len = 0;
    BOOL ok;
    UINT i;

    memcpy(buffer, block, sizeof(block));
    ok = VerQueryValueW(buffer, L"\\Group\\Name", &ptr, &len);

    printf("ok=%d len=%u units=", ok, len);
    if (ok) {
        const WCHAR *units = (const WCHAR *)ptr;
        for (i = 0; i < len; i++) printf("%04x", (unsigned)units[i]);
    }
    putchar('\n');
    return 0;
}
