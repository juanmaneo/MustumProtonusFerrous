#include <windows.h>
#include <stdio.h>
#include <winver.h>

static WORD block[] = {
    124, 0, 0, 'R', 'o', 'o', 't', 0,
    10, 0, 0, 0x0061, 0, 0,
    10, 0, 0, 0x00e9, 0, 0,
    10, 0, 0, 0x03b2, 0, 0,
    10, 0, 0, 0x044f, 0, 0,
    10, 0, 0, 0x0069, 0, 0,
    10, 0, 0, 0x0131, 0, 0,
    10, 0, 0, 0x03c3, 0, 0,
    10, 0, 0, 0x03c2, 0, 0,
    10, 0, 0, 0x017f, 0, 0
};

static WORD dotless_block[] = {
    28, 0, 0, 'R', 'o', 'o', 't', 0,
    10, 0, 0, 0x0131, 0, 0
};

static WORD kelvin_block[] = {
    28, 0, 0, 'R', 'o', 'o', 't', 0,
    10, 0, 0, 0x212a, 0, 0
};

static unsigned int query_block(const WORD *resource, const WCHAR *key)
{
    LPVOID value = NULL;
    UINT length = 0;
    return (unsigned int)!!VerQueryValueW(resource, key, &value, &length);
}

static unsigned int query(const WCHAR *key)
{
    return query_block(block, key);
}

int main(void)
{
    printf("ascii=%u latin=%u latin_exact=%u greek=%u greek_exact=%u cyrillic=%u cyrillic_exact=%u dotted_i=%u dotless_i_fold=%u sigma_upper=%u sigma_final=%u kelvin_fold=%u long_s_fold=%u null_root=%u empty_root=%u\n",
           query(L"A"), query(L"\u00c9"), query(L"\u00e9"),
           query(L"\u0392"), query(L"\u03b2"),
           query(L"\u042f"), query(L"\u044f"),
           query(L"\u0130"), query_block(dotless_block, L"I"),
           query(L"\u03a3"), query(L"\u03c2"),
           query_block(kelvin_block, L"K"), query(L"S"),
           query(NULL), query(L""));
    return 0;
}
