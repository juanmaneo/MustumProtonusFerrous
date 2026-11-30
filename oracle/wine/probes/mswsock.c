#include <winsock2.h>
#include <windows.h>
#include <mswsock.h>
#include <stdio.h>

typedef int (WINAPI *wsa_recv_ex_fn)(SOCKET, char *, int, int *);

int main(void)
{
    union {
        FARPROC proc;
        wsa_recv_ex_fn fn;
    } entry;
    HMODULE module = LoadLibraryA("mswsock.dll");
    int result;

    if (!module) return 1;
    entry.proc = GetProcAddress(module, "WSARecvEx");
    if (!entry.proc) {
        FreeLibrary(module);
        return 1;
    }

    result = entry.fn(INVALID_SOCKET, NULL, 0, NULL);
    printf("WSARecvEx=%d\n", result);
    FreeLibrary(module);
    return 0;
}
