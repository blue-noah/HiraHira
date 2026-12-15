/*
 * HiraHira per Amiga, passo 2 del piano `docs/plans/porting-amiga.md`: "hello AGA".
 *
 * Apre uno schermo Intuition PAL lowres 320x256 a 256 colori AGA, ci copia un dipinto del
 * giardino ridotto a 192 colori, aspetta un tasto, un clic o il fuoco del joystick e torna al
 * Workbench. Usa solo le chiamate del sistema (ADR 0024): niente presa del sistema, il
 * multitasking resta attivo e l'uscita chiude quello che ha aperto, in ordine inverso.
 *
 * Codici di uscita: 0 se tutto va bene, 20 se mancano il chipset AGA, la memoria o lo schermo.
 */

#include <exec/types.h>
#include <exec/memory.h>
#include <graphics/gfx.h>
#include <graphics/gfxbase.h>
#include <graphics/displayinfo.h>
#include <graphics/modeid.h>
#include <intuition/intuition.h>
#include <intuition/screens.h>
#include <devices/inputevent.h>
#include <hardware/cia.h>
#include <libraries/lowlevel.h>
#include <proto/dos.h>
#include <proto/exec.h>
#include <proto/graphics.h>
#include <proto/intuition.h>
#include <proto/lowlevel.h>

#define WIDTH 320
#define HEIGHT 256
#define DEPTH 8
#define COLOURS (1 << DEPTH)
#define ROW_BYTES (WIDTH / 8)
#define MODE_ID (PAL_MONITOR_ID | LORES_KEY)
#define POINTER_BYTES (6 * sizeof(UWORD))
#define RETURN_OK 0
#define RETURN_FAIL 20

/* Il dipinto, incluso da garden.s: 256 colori RGB a 8 bit, poi 8 bitplane da 256 righe. */
extern const UBYTE garden[];

struct GfxBase *GfxBase;
struct IntuitionBase *IntuitionBase;
struct Library *LowLevelBase;

/* La palette per SA_Colors32: quanti colori e da quale, tre long per colore, uno zero. */
static ULONG palette[1 + COLOURS * 3 + 1];

static void fill_palette(void)
{
    const UBYTE *rgb = garden;
    palette[0] = ((ULONG)COLOURS << 16) | 0;
    for (int i = 0; i < COLOURS * 3; i++) {
        /* Il colore a 8 bit ripetuto su tutti i 32 bit, come vuole LoadRGB32. */
        palette[1 + i] = (ULONG)rgb[i] * 0x01010101UL;
    }
    palette[1 + COLOURS * 3] = 0;
}

/*
 * Il chipset AGA acceso. Su un Workbench l'ha già fatto C:SetPatch all'avvio; la ROM AROS,
 * avviata senza disco di sistema come fa Copperline con --run, lascia il chipset in modo ECS.
 * SetChipRev è la funzione pubblica che SetPatch chiama: accende solo ciò che il chipset ha.
 */
static BOOL aga_enabled(void)
{
    if ((GfxBase->ChipRevBits0 & GFXF_AA_ALICE) == 0) {
        SetChipRev(SETCHIPREV_BEST);
    }
    return (GfxBase->ChipRevBits0 & GFXF_AA_ALICE) != 0;
}

/*
 * Il modo PAL lowres esiste e arriva a 8 bitplane: lo chiediamo al database dei modi video
 * invece di guardare il chipset, così vale anche per la ROM AROS e, un giorno, per le schede RTG.
 */
static BOOL mode_has_256_colours(ULONG mode)
{
    struct DimensionInfo dimensions;
    DisplayInfoHandle handle = FindDisplayInfo(mode);
    return handle != NULL
        && GetDisplayInfoData(handle, (UBYTE *)&dimensions, sizeof(dimensions), DTAG_DIMS, mode) > 0
        && dimensions.MaxDepth >= DEPTH;
}

/* Il dipinto in una BitMap amica dello schermo, pronta per la blittata. */
static struct BitMap *load_painting(struct BitMap *friend)
{
    struct BitMap *bitmap = AllocBitMap(WIDTH, HEIGHT, DEPTH, BMF_DISPLAYABLE, friend);
    if (bitmap == NULL) {
        return NULL;
    }
    const UBYTE *planes = garden + COLOURS * 3;
    for (int plane = 0; plane < DEPTH; plane++) {
        for (int y = 0; y < HEIGHT; y++) {
            /* Planes e BytesPerRow valgono anche per le BitMap interlacciate. */
            CopyMem((APTR)(planes + (plane * HEIGHT + y) * ROW_BYTES),
                    bitmap->Planes[plane] + y * bitmap->BytesPerRow, ROW_BYTES);
        }
    }
    return bitmap;
}

/* Il fuoco del joystick nella porta 2: con lowlevel.library se c'è, altrimenti dal CIA-A. */
static BOOL fire_pressed(void)
{
    if (LowLevelBase != NULL) {
        return (ReadJoyPort(1) & JPF_BUTTON_RED) != 0;
    }
    /* Solo lettura: il bit /FIR1 della porta A del CIA-A è basso quando il fuoco è premuto. */
    volatile const struct CIA *ciaa = (volatile const struct CIA *)0xbfe001;
    return (ciaa->ciapra & CIAF_GAMEPORT1) == 0;
}

/* Aspetta il primo tasto, clic o fuoco premuto dopo l'apertura, un fotogramma alla volta. */
static void wait_for_input(struct Window *window)
{
    BOOL fire_was_down = fire_pressed();
    for (;;) {
        WaitTOF();
        struct IntuiMessage *message;
        BOOL done = FALSE;
        while ((message = (struct IntuiMessage *)GetMsg(window->UserPort)) != NULL) {
            ULONG class = message->Class;
            UWORD code = message->Code;
            ReplyMsg((struct Message *)message);
            if (class == IDCMP_RAWKEY && (code & IECODE_UP_PREFIX) == 0) {
                done = TRUE;
            }
            if (class == IDCMP_MOUSEBUTTONS && code == SELECTDOWN) {
                done = TRUE;
            }
        }
        BOOL fire_down = fire_pressed();
        if (done || (fire_down && !fire_was_down)) {
            return;
        }
        fire_was_down = fire_down;
    }
}

static int show(void)
{
    if (!aga_enabled() || !mode_has_256_colours(MODE_ID)) {
        PutStr("HiraHira needs the AGA chipset.\n");
        return RETURN_FAIL;
    }
    fill_palette();
    /* Dietro gli altri schermi finché il dipinto non è al suo posto: niente lampi. */
    struct Screen *screen = OpenScreenTags(NULL,
        SA_DisplayID, MODE_ID,
        SA_Width, WIDTH, SA_Height, HEIGHT, SA_Depth, DEPTH,
        SA_Colors32, (ULONG)palette,
        SA_Type, CUSTOMSCREEN, SA_Quiet, TRUE, SA_ShowTitle, FALSE,
        SA_Draggable, FALSE, SA_Exclusive, TRUE, SA_Behind, TRUE,
        SA_Title, (ULONG)"HiraHira",
        TAG_DONE);
    if (screen == NULL) {
        PutStr("HiraHira cannot open a 320x256 screen with 256 colours.\n");
        return RETURN_FAIL;
    }
    int result = RETURN_FAIL;
    struct BitMap *painting = load_painting(screen->RastPort.BitMap);
    /* Il puntatore vuoto, una riga trasparente: controllo, dati e fine, in Chip RAM. */
    UWORD *pointer = AllocMem(POINTER_BYTES, MEMF_CHIP | MEMF_CLEAR);
    struct Window *window = OpenWindowTags(NULL,
        WA_CustomScreen, (ULONG)screen,
        WA_Left, 0, WA_Top, 0, WA_Width, WIDTH, WA_Height, HEIGHT,
        WA_Borderless, TRUE, WA_Backdrop, TRUE, WA_Activate, TRUE, WA_RMBTrap, TRUE,
        WA_NoCareRefresh, TRUE, WA_SimpleRefresh, TRUE,
        WA_IDCMP, IDCMP_RAWKEY | IDCMP_MOUSEBUTTONS,
        TAG_DONE);
    if (painting != NULL && pointer != NULL && window != NULL) {
        SetPointer(window, pointer, 1, 16, 0, 0);
        BltBitMapRastPort(painting, 0, 0, &screen->RastPort, 0, 0, WIDTH, HEIGHT, 0xc0);
        WaitBlit();
        ScreenToFront(screen);
        wait_for_input(window);
        result = RETURN_OK;
    } else {
        PutStr("HiraHira is out of memory.\n");
    }
    if (window != NULL) {
        ClearPointer(window);
        CloseWindow(window);
    }
    if (pointer != NULL) {
        FreeMem(pointer, POINTER_BYTES);
    }
    if (painting != NULL) {
        /* La blittata deve essere finita prima di liberare la sorgente. */
        WaitBlit();
        FreeBitMap(painting);
    }
    CloseScreen(screen);
    return result;
}

int main(void)
{
    int result = RETURN_FAIL;
    /* La versione 39 è AmigaOS 3.0, la prima con AGA, AllocBitMap e SA_Colors32. */
    GfxBase = (struct GfxBase *)OpenLibrary((CONST_STRPTR)"graphics.library", 39);
    IntuitionBase = (struct IntuitionBase *)OpenLibrary((CONST_STRPTR)"intuition.library", 39);
    LowLevelBase = OpenLibrary((CONST_STRPTR)"lowlevel.library", 40);
    if (GfxBase != NULL && IntuitionBase != NULL) {
        result = show();
    } else {
        PutStr("HiraHira needs AmigaOS 3.0 or later.\n");
    }
    if (LowLevelBase != NULL) {
        CloseLibrary(LowLevelBase);
    }
    if (IntuitionBase != NULL) {
        CloseLibrary((struct Library *)IntuitionBase);
    }
    if (GfxBase != NULL) {
        CloseLibrary((struct Library *)GfxBase);
    }
    return result;
}
