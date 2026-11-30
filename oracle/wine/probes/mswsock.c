#include <winsock2.h>
#include <windows.h>
#include <mswsock.h>
#include <stdio.h>

int main(void)
{
    int result = WSARecvEx(INVALID_SOCKET, NULL, 0, NULL);
    printf("WSARecvEx=%d\n", result);
    return 0;
}
