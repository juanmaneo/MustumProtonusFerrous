#include <windows.h>
#include <stdio.h>
#include <string.h>

#define LANG_ID 0x0409
#define MENU_ID 24641

static char serialized[32768];
static size_t serialized_length;

static int append_text(const char *text)
{
    size_t length = strlen(text);
    if (length > sizeof(serialized) - serialized_length) return 0;
    memcpy(serialized + serialized_length, text, length);
    serialized_length += length;
    return 1;
}

static int append_item(HMENU menu, int position)
{
    char text[512] = {0};
    char line[600];
    HMENU submenu;
    int index;
    int length;

    GetMenuStringA(menu, (UINT)position, text, sizeof(text), MF_BYPOSITION);
    submenu = GetSubMenu(menu, position);
    if (submenu)
    {
        length = snprintf(line, sizeof(line), "P%s\n", text);
        if (length < 0 || (size_t)length >= sizeof(line) || !append_text(line)) return 0;
        for (index = 0; index < GetMenuItemCount(submenu); ++index)
            if (!append_item(submenu, index)) return 0;
        return append_text("E\n");
    }

    length = snprintf(line, sizeof(line), "C%s\t%u\n", text, (unsigned int)GetMenuItemID(menu, position));
    return length >= 0 && (size_t)length < sizeof(line) && append_text(line);
}

static unsigned long fingerprint(const char *bytes, size_t length)
{
    unsigned long hash = 0x811c9dc5u;
    size_t index;
    for (index = 0; index < length; ++index)
        hash = (hash ^ (unsigned char)bytes[index]) * 0x01000193u;
    return hash & 0xffffffffu;
}

int main(void)
{
    HMODULE module = LoadLibraryA("shdoclc.dll");
    const unsigned int string_ids[] = {2213, 8403, 8404};
    const char *expected_strings[] = {"Wine Internet Explorer", "&w&bPage &p", "&u&b&d"};
    LPCSTR expected_html_type = MAKEINTRESOURCEA(RT_HTML);
    HRSRC html_resource;
    HGLOBAL html_loaded;
    const char *html_bytes;
    DWORD html_size;
    HMENU menu;
    int index;

    if (!module)
    {
        printf("load-failed=%lu\n", (unsigned long)GetLastError());
        return 2;
    }
    if (GetProcAddress(module, "DllMain"))
    {
        printf("unexpected-export=DllMain\n");
        return 3;
    }
    for (index = 0; index < 3; ++index)
    {
        char text[256] = {0};
        int length = LoadStringA(module, string_ids[index], text, sizeof(text));
        if (length < 0 || strcmp(text, expected_strings[index]))
        {
            printf("string-mismatch=id:%u length:%d text:%s\n", string_ids[index], length, text);
            return 4;
        }
        printf("string=%u len=%d text=%s\n", string_ids[index], length, text);
    }

    html_resource = FindResourceExA(module, expected_html_type, "ERROR.HTM", LANG_ID);
    if (!html_resource)
    {
        printf("html-resource-missing=%lu\n", (unsigned long)GetLastError());
        return 5;
    }
    html_size = SizeofResource(module, html_resource);
    html_loaded = LoadResource(module, html_resource);
    html_bytes = (const char *)LockResource(html_loaded);
    if (!html_loaded || !html_bytes)
    {
        printf("html-load-failed=%lu\n", (unsigned long)GetLastError());
        return 6;
    }
    printf("html=ERROR.HTM lang=%04x size=%lu fnv=%08lx\n", LANG_ID,
           (unsigned long)html_size, fingerprint(html_bytes, html_size));

    menu = LoadMenuA(module, MAKEINTRESOURCEA(MENU_ID));
    if (!menu || GetMenuItemCount(menu) != 12)
    {
        printf("menu-load-failed=count:%d error:%lu\n", menu ? GetMenuItemCount(menu) : -1,
               (unsigned long)GetLastError());
        return 7;
    }
    printf("menu-count=%d\n", GetMenuItemCount(menu));
    for (index = 0; index < GetMenuItemCount(menu); ++index)
    {
        HMENU popup = GetSubMenu(menu, index);
        int count = popup ? GetMenuItemCount(popup) : -1;
        serialized_length = 0;
        if (!popup || !append_item(menu, index))
        {
            printf("menu-serialize-failed=%d\n", index);
            return 8;
        }
        printf("menu=%d items=%d fnv=%08lx\n", index, count,
               fingerprint(serialized, serialized_length));
    }
    DestroyMenu(menu);
    FreeLibrary(module);
    return 0;
}
