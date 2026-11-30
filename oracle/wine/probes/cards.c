#include <windows.h>
#include <stdio.h>

typedef BOOL (WINAPI *cdt_draw_ext_fn)(HDC, int, int, int, int, int, int, DWORD);

static int suit_from_card(int card)
{
    return card & 3;
}

static int face_from_card(int card)
{
    return card >> 2;
}

int main(void)
{
    union {
        FARPROC proc;
        cdt_draw_ext_fn fn;
    } entry;
    HMODULE cards = LoadLibraryA("cards.dll");
    BOOL invalid_card, invalid_mode;

    if (!cards) return 1;
    entry.proc = GetProcAddress(cards, "cdtDrawExt");
    if (!entry.proc) {
        FreeLibrary(cards);
        return 1;
    }

    printf("card_0=suit=%d,face=%d\n", suit_from_card(0), face_from_card(0));
    printf("card_3=suit=%d,face=%d\n", suit_from_card(3), face_from_card(3));
    printf("card_4=suit=%d,face=%d\n", suit_from_card(4), face_from_card(4));
    printf("card_51=suit=%d,face=%d\n", suit_from_card(51), face_from_card(51));

    invalid_card = entry.fn(NULL, 0, 0, 71, 96, -1, 0, 0);
    invalid_mode = entry.fn(NULL, 0, 0, 71, 96, 0, 8, 0);
    printf("invalid_card=%d\n", invalid_card != FALSE);
    printf("invalid_mode=%d\n", invalid_mode != FALSE);

    FreeLibrary(cards);
    return 0;
}
