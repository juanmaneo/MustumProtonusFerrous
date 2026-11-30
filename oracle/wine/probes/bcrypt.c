#include <windows.h>
#include <bcrypt.h>
#include <stdio.h>

int main(void)
{
    BOOLEAN enabled = TRUE;
    NTSTATUS status = BCryptGetFipsAlgorithmMode(&enabled);
    NTSTATUS null_status = BCryptGetFipsAlgorithmMode(NULL);

    printf("status=%08x enabled=%u null_status=%08x\n",
           (unsigned int)status, (unsigned int)enabled, (unsigned int)null_status);
    return 0;
}
