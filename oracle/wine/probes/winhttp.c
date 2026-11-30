#include <windows.h>
#include <winhttp.h>
#include <stdio.h>

int main(void)
{
    static const WCHAR url[] = L"http://h:4294967296/";
    URL_COMPONENTS components = {0};
    BOOL ok;

    components.dwStructSize = sizeof(components);
    ok = WinHttpCrackUrl(url, 0, 0, &components);
    if (ok)
        printf("crack=1 port=%u\n", (unsigned int)components.nPort);
    else
        printf("crack=0 error=%lu\n", (unsigned long)GetLastError());
    return 0;
}
