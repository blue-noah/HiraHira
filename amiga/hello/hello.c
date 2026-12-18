/*
 * HiraHira for Amiga, step 2 of the plan `docs/plans/porting-amiga.md`: "hello AGA".
 *
 * Opens a 320x256 PAL lowres Intuition screen with 256 AGA colours, copies onto it a garden
 * painting reduced to 192 colours, waits for a key, a click or the joystick fire button and returns
 * to the Workbench. It uses only system calls (ADR 0024): no system takeover, multitasking
 * stays active and the exit closes what it opened, in reverse order.
 *
 * Exit codes: 0 if all goes well, 20 if the AGA chipset, the memory or the screen is missing.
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

/* The painting, included by garden.s: 256 8-bit RGB colours, then 8 bitplanes of 256 rows. */
extern const UBYTE garden[];

struct GfxBase *GfxBase;
struct IntuitionBase *IntuitionBase;
struct Library *LowLevelBase;

/* The palette for SA_Colors32: how many colours and from which, three longs per colour, a zero. */
static ULONG palette[1 + COLOURS * 3 + 1];

static void fill_palette(void)
{
    const UBYTE *rgb = garden;
    palette[0] = ((ULONG)COLOURS << 16) | 0;
    for (int i = 0; i < COLOURS * 3; i++) {
        /* The 8-bit colour repeated over all 32 bits, as LoadRGB32 wants. */
        palette[1 + i] = (ULONG)rgb[i] * 0x01010101UL;
    }
    palette[1 + COLOURS * 3] = 0;
}

/*
 * The AGA chipset switched on. On a Workbench C:SetPatch has already done it at boot; the AROS ROM,
 * booted without a system disk as Copperline does with --run, leaves the chipset in ECS mode.
 * SetChipRev is the public function SetPatch calls: it switches on only what the chipset has.
 */
static BOOL aga_enabled(void)
{
    if ((GfxBase->ChipRevBits0 & GFXF_AA_ALICE) == 0) {
        SetChipRev(SETCHIPREV_BEST);
    }
    return (GfxBase->ChipRevBits0 & GFXF_AA_ALICE) != 0;
}

/*
 * The PAL lowres mode exists and goes up to 8 bitplanes: we ask the display mode database
 * instead of looking at the chipset, so it also holds for the AROS ROM and, one day, for RTG cards.
 */
static BOOL mode_has_256_colours(ULONG mode)
{
    struct DimensionInfo dimensions;
    DisplayInfoHandle handle = FindDisplayInfo(mode);
    return handle != NULL
        && GetDisplayInfoData(handle, (UBYTE *)&dimensions, sizeof(dimensions), DTAG_DIMS, mode) > 0
        && dimensions.MaxDepth >= DEPTH;
}

/* The painting in a BitMap that is a friend of the screen, ready for the blit. */
static struct BitMap *load_painting(struct BitMap *friend)
{
    struct BitMap *bitmap = AllocBitMap(WIDTH, HEIGHT, DEPTH, BMF_DISPLAYABLE, friend);
    if (bitmap == NULL) {
        return NULL;
    }
    const UBYTE *planes = garden + COLOURS * 3;
    for (int plane = 0; plane < DEPTH; plane++) {
        for (int y = 0; y < HEIGHT; y++) {
            /* Planes and BytesPerRow also hold for interleaved BitMaps. */
            CopyMem((APTR)(planes + (plane * HEIGHT + y) * ROW_BYTES),
                    bitmap->Planes[plane] + y * bitmap->BytesPerRow, ROW_BYTES);
        }
    }
    return bitmap;
}

/* The joystick fire button in port 2: with lowlevel.library if present, otherwise from the CIA-A. */
static BOOL fire_pressed(void)
{
    if (LowLevelBase != NULL) {
        return (ReadJoyPort(1) & JPF_BUTTON_RED) != 0;
    }
    /* Read only: the /FIR1 bit of the CIA-A's port A is low when fire is pressed. */
    volatile const struct CIA *ciaa = (volatile const struct CIA *)0xbfe001;
    return (ciaa->ciapra & CIAF_GAMEPORT1) == 0;
}

/* Waits for the first key, click or fire pressed after opening, one frame at a time. */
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
    /* Behind the other screens until the painting is in place: no flashes. */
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
    /* The empty pointer, one transparent row: control, data and end, in Chip RAM. */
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
        /* The blit must be finished before freeing the source. */
        WaitBlit();
        FreeBitMap(painting);
    }
    CloseScreen(screen);
    return result;
}

int main(void)
{
    int result = RETURN_FAIL;
    /* Version 39 is AmigaOS 3.0, the first with AGA, AllocBitMap and SA_Colors32. */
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
