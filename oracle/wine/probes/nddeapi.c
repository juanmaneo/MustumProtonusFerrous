#include <windows.h>
#include <stdio.h>

typedef BOOL (WINAPI *is_valid_a_fn)(LPSTR);
typedef BOOL (WINAPI *is_valid_w_fn)(LPWSTR);

int main(void)
{
    HMODULE nddeapi = LoadLibraryA("nddeapi.dll");
    is_valid_a_fn is_valid_share_name_a;
    is_valid_a_fn is_valid_app_topic_list_a;
    is_valid_w_fn is_valid_share_name_w;
    is_valid_w_fn is_valid_app_topic_list_w;
    char share_name_a[] = "SHARE";
    char app_topic_list_a[] = "TOPIC";
    WCHAR share_name_w[] = L"SHARE";
    WCHAR app_topic_list_w[] = L"TOPIC";

    if (!nddeapi) return 1;

    is_valid_share_name_a = (is_valid_a_fn)GetProcAddress(nddeapi, "NDdeIsValidShareNameA");
    is_valid_app_topic_list_a = (is_valid_a_fn)GetProcAddress(nddeapi, "NDdeIsValidAppTopicListA");
    is_valid_share_name_w = (is_valid_w_fn)GetProcAddress(nddeapi, "NDdeIsValidShareNameW");
    is_valid_app_topic_list_w = (is_valid_w_fn)GetProcAddress(nddeapi, "NDdeIsValidAppTopicListW");
    if (!is_valid_share_name_a || !is_valid_app_topic_list_a ||
        !is_valid_share_name_w || !is_valid_app_topic_list_w) return 2;

    printf("share_name_a=%u\n", (unsigned int)is_valid_share_name_a(share_name_a));
    printf("app_topic_list_a=%u\n", (unsigned int)is_valid_app_topic_list_a(app_topic_list_a));
    printf("share_name_w=%u\n", (unsigned int)is_valid_share_name_w(share_name_w));
    printf("app_topic_list_w=%u\n", (unsigned int)is_valid_app_topic_list_w(app_topic_list_w));
    return 0;
}
