#include <windows.h>
#include <stdio.h>
#include <winver.h>

static WORD block[] = {
    64, 0, 0, 'R', 'o', 'o', 't', 0,
    10, 0, 0, 0x0061, 0, 0,
    10, 0, 0, 0x00e9, 0, 0,
    10, 0, 0, 0x03b2, 0, 0,
    10, 0, 0, 0x044f, 0, 0
};

static unsigned int query(const WCHAR *key)
{
    LPVOID value = NULL;
    UINT length = 0;
    return (unsigned int)!!VerQueryValueW(block, key, &value, &length);
}

int main(void)
{
    printf("ascii=%u latin=%u latin_exact=%u greek=%u greek_exact=%u cyrillic=%u cyrillic_exact=%u\n",
           query(L"A"), query(L"\u00c9"), query(L"\u00e9"),
           query(L"\u0392"), query(L"\u03b2"),
           query(L"\u042f"), query(L"\u044f"));
    return 0;
}
