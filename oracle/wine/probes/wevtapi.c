#include <windows.h>
#include <winevt.h>
#include <stdio.h>
#include <stdint.h>

int main(void)
{
    const DWORD sentinel = 0x12345678;
    EVT_HANDLE channel;
    EVT_HANDLE events[1] = { NULL };
    DWORD returned = 0, used = 0, short_used = 0, error;
    BOOL ret;
    struct
    {
        EVT_VARIANT variant;
        WCHAR path[64];
    } property;
    const WCHAR *p;

    printf("open_session_null=%u\n", EvtOpenSession(0, NULL, 0, 0) == NULL);
    channel = EvtOpenChannelConfig(NULL, NULL, 0);
    printf("open_channel_config=%08llX\n", (unsigned long long)(uintptr_t)channel);

    SetLastError(sentinel);
    ret = EvtNextChannelPath(NULL, 0, NULL, NULL);
    error = GetLastError();
    printf("next_channel_path_ret=%u\n", (unsigned int)ret);
    printf("next_channel_path_error=%08lX\n", (unsigned long)error);

    printf("set_channel_config_property_ret=%u\n",
           (unsigned int)EvtSetChannelConfigProperty(channel, 0, 0, NULL));
    printf("close_ret=%u\n", (unsigned int)EvtClose(NULL));

    SetLastError(sentinel);
    ret = EvtNext(NULL, 0, events, 0, 0, &returned);
    error = GetLastError();
    printf("next_ret=%u\n", (unsigned int)ret);
    printf("next_error=%08lX\n", (unsigned long)error);

    SetLastError(sentinel);
    ret = EvtGetChannelConfigProperty(channel, EvtChannelLoggingConfigLogFilePath,
                                      0, 0, NULL, &short_used);
    error = GetLastError();
    printf("channel_property_short_ret=%u\n", (unsigned int)ret);
    printf("channel_property_short_error=%08lX\n", (unsigned long)error);
    printf("channel_property_required=%lu\n", (unsigned long)short_used);

    ZeroMemory(&property, sizeof(property));
    property.variant.Count = 0xdeadbeef;
    property.variant.Type = 0xdeadbeef;
    used = short_used;
    SetLastError(sentinel);
    ret = EvtGetChannelConfigProperty(channel, EvtChannelLoggingConfigLogFilePath,
                                      0, used, &property.variant, &used);
    error = GetLastError();
    printf("channel_property_ret=%u\n", (unsigned int)ret);
    printf("channel_property_success_error=%08lX\n", (unsigned long)error);
    printf("channel_property_count=%08lX\n", (unsigned long)property.variant.Count);
    printf("channel_property_type=%lu\n", (unsigned long)property.variant.Type);
    printf("channel_property_used=%lu\n", (unsigned long)used);
    printf("channel_property_path=");
    for (p = property.variant.StringVal; *p; ++p)
        putchar((char)*p);
    putchar('\n');

    return 0;
}
