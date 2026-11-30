#include <stdio.h>
#include <windows.h>
#include <wininet.h>

int main(void)
{
    static const SYSTEMTIME time = {2005, 1, 5, 7, 12, 6, 35, 0};
    WCHAR buffer[INTERNET_RFC1123_BUFSIZE];

    if (!InternetTimeFromSystemTimeW(&time, INTERNET_RFC1123_FORMAT, buffer, sizeof(buffer)))
    {
        puts("rfc1123=failed");
        return 1;
    }

    printf("rfc1123=%ls\n", buffer);
    return 0;
}
