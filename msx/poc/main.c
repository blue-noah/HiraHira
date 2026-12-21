/*
 * HiraHira on the MSX2++: the proof of concept on the V9968 (plan docs/plans/msx-port.md,
 * ADR 0038).
 *
 * At the start the V9968's extended registers are unlocked and the chip is put in its extended
 * mode; if it does not then say it is a V9968 (VDP ID 3), a message says so and the proof stops.
 *
 * The spring painting, the field of washi paper inside the kakejiku, the ema with the title and
 * the next pair, on one of two screens, chosen when it is compiled:
 *
 *  - SCREEN 11 (the default): the painting in YJK; the blossoms and the letters are drawn by the
 *    command engine from page 1 of the VRAM, mask with AND and colour with OR, so that the rims
 *    in palette colours keep the chroma of the painting under them;
 *  - SCREEN 8 with the extended palette (-DSCREEN8): 256 colours chosen from 32 768, the
 *    blossoms and the letters drawn with one TIMP copy each.
 *
 * On both, the falling pair and eight cherry petals are sprites of mode 3, with a colour of their
 * own in each dot, and the PSG plays a short tune in the yo scale.
 *
 * mark() calls are breakpoints for the openMSX script (msx/tools/poc.tcl), which measures how
 * long each piece of work takes in emulated time.
 */

#include <stdint.h>

#include "assets.h"

__sfr __at 0x98 VDP_DATA;
__sfr __at 0x99 VDP_CONTROL;
__sfr __at 0x9A VDP_PALETTE;
__sfr __at 0x9B VDP_INDIRECT;
/* The V9968's port 4: the interrupt flags and the lock of the extended registers. */
__sfr __at 0x9C VDP_INTERRUPTS;
__sfr __at 0xA0 PSG_ADDRESS;
__sfr __at 0xA1 PSG_DATA;

/* ASCII16: the bank of page 2. */
#define PAGE2_BANK (*(volatile uint8_t *)0x7000)
/* The BIOS's MSX ID: bit 7 set on a 50 Hz machine. */
#define MSX_ID (*(const uint8_t *)0x002B)

/* The sprites of mode 3: the attributes past line 250 of page 0, 8 bytes a sprite; the
   patterns' sheet at 0x20000, in the upper 128 KB that the extended mode opens. */
#define SPRITE_ATTRIBUTES 0xFA00u
#define SPRITE_SHEET_PAGE 2u
/* A Y of 216 hides this sprite and all those after it. */
#define HIDE 216u
#define PAIR 2u
#define PETALS 8u
#define SPRITES (PAIR + PETALS)

/* The command engine: LMMM with a logical operation. */
#define LMMM_AND 0x91u
#define LMMM_OR 0x92u
#define LMMM_TIMP 0x98u
/* HMMM: a byte copy, without logical operations. */
#define HMMM 0xD0u

/* What mark() says to the script. */
enum { LOAD_START = 1, LOAD_END, FRAME_START, FRAME_END, STAMP_START, STAMP_END, PETALS_END, CELL_START, CELL_END };

extern void vram_write(const uint8_t *source, uint16_t length);
extern void petals_move(uint8_t tile);
extern void mark(uint8_t what);
extern void message(const char *text);

/* The interrupts are off whenever the VDP is spoken to: the BIOS's handler reads S#0. */
static void reg(uint8_t number, uint8_t value)
{
    VDP_CONTROL = value;
    VDP_CONTROL = 0x80 | number;
}

static uint8_t status(uint8_t number)
{
    uint8_t value;
    reg(15, number);
    value = VDP_CONTROL;
    reg(15, 0);
    return value;
}

/* The next VRAM writes go to page * 64 KB + address. */
static void vram_at(uint8_t page, uint16_t address)
{
    reg(14, (uint8_t)((page << 2) | (address >> 14)));
    VDP_CONTROL = (uint8_t)address;
    VDP_CONTROL = (uint8_t)(((address >> 8) & 0x3F) | 0x40);
}

/* From the ROM, from bank and address in page 2, to the VRAM already addressed. */
static void rom_to_vram(uint8_t bank, uint16_t address, uint16_t length)
{
    while (length) {
        uint16_t room = 0xC000u - address;
        uint16_t chunk = length < room ? length : room;
        PAGE2_BANK = bank;
        vram_write((const uint8_t *)address, chunk);
        length -= chunk;
        bank++;
        address = 0x8000u;
    }
}

static void wait_command(void)
{
    reg(15, 2);
    while (VDP_CONTROL & 1) {
    }
    reg(15, 0);
}

static void indirect16(uint16_t value)
{
    VDP_INDIRECT = (uint8_t)value;
    VDP_INDIRECT = (uint8_t)(value >> 8);
}

/* LMMM from (sx, sy) to (dx, dy), nx × ny pixels, with operation op. */
static void copy(uint16_t sx, uint16_t sy, uint16_t dx, uint16_t dy, uint8_t nx, uint8_t ny, uint8_t op)
{
    wait_command();
    reg(17, 32); /* R#32 onwards, auto-increment */
    indirect16(sx);
    indirect16(sy);
    indirect16(dx);
    indirect16(dy);
    indirect16(nx);
    indirect16(ny);
    VDP_INDIRECT = 0; /* CLR */
    VDP_INDIRECT = 0; /* ARG: right and down */
    VDP_INDIRECT = op;
}

/* A stamp of the sheet: its colour at colour_x, in the sheet's row row; on SCREEN 11 its mask at
   mask_x. */
static void stamp(uint8_t colour_x, uint8_t mask_x, uint8_t row, uint8_t x, uint8_t y, uint8_t width,
                  uint8_t height)
{
#ifdef SCREEN8
    (void)mask_x;
    copy(colour_x, SHEET_Y + row, x, y, width, height, LMMM_TIMP);
#else
    copy(mask_x, SHEET_Y + row, x, y, width, height, LMMM_AND);
    copy(colour_x, SHEET_Y + row, x, y, width, height, LMMM_OR);
#endif
}

static void blossom(uint8_t place, uint8_t x, uint8_t y)
{
    stamp(place * CELL, BLOSSOM_MASK_X + place * CELL, 0, x, y, CELL, CELL);
}

/* Unlocks the V9968's extended registers and puts it in its extended mode, as the V9968
   Technical Data Book says (sections 2.7 and 3.1): whether it is a V9968, VDP ID 3 in S#1. */
static uint8_t v9968(void)
{
    VDP_INTERRUPTS = 0x00; /* bit 7 = 0: LockExtReg off */
    reg(21, 0x3A);         /* V58 = 0: the extended mode; the other bits as HRA!'s demos have them */
    return ((status(1) >> 1) & 0x1F) == 3;
}

static void screen(uint8_t fifty)
{
    reg(20, 0x18);              /* SP3, sprite mode 3, and EPAL, the extended palette; first,
                                   because SP3 changes how the VRAM is laid out */
    reg(0, 0x0E);               /* G7 */
    reg(1, 0x02);               /* screen off */
    reg(2, 0x1F);               /* page 0 */
    reg(5, 0xF7);               /* sprite attributes at 0xFA00 ... */
    reg(11, 0x01);
    reg(6, SPRITE_SHEET_PAGE << 5); /* ... the patterns' sheet at 0x20000 */
    reg(7, 0x00);               /* border */
    reg(9, fifty ? 0x82 : 0x80); /* 212 lines */
    reg(23, 0);
#ifdef SCREEN8
    reg(8, 0x28);               /* colour 0 is a colour, sprites on */
    reg(25, 0x00);              /* SCREEN 8 */
#else
    reg(8, 0x08);               /* sprites on */
    reg(25, 0x18);              /* YJK with YAE: SCREEN 11 */
#endif
    reg(26, 0);
    reg(27, 0);
}

/* The extended palette takes three bytes an entry, red, green and blue, 0-31 each. */
static void load_palette(uint8_t entry, const uint8_t *bytes, uint16_t length)
{
    reg(16, entry);
    while (length--) {
        VDP_PALETTE = *bytes++;
    }
}

/* ---- The sprites ---- */

const int8_t sway[32] = {0,  1,  2,  3,  4,  5,  5,  6,  6,  6,  5,  5,  4,  3,  2,  1,
                                0, -1, -2, -3, -4, -5, -5, -6, -6, -6, -5, -5, -4, -3, -2, -1};

struct petal {
    uint16_t y; /* 8.8 fixed point */
    uint8_t x;
    uint8_t speed;
    uint8_t phase;
};

struct petal petals[PETALS];
/* The sprites' attributes, 8 bytes each: Y, size and Y's high bits, height, flips and palette
   set, X, sheet page and X's high bits, width, tile. The pair first, then the petals. */
uint8_t attributes[SPRITES * 8 + 1];
static uint8_t falling;

static void sprites_start(void)
{
    uint8_t at;
    uint8_t *attribute = attributes;
    struct petal *petal = petals;
    vram_at(SPRITE_SHEET_PAGE, 0);
    vram_write(sprite_sheet, sizeof sprite_sheet);
    for (at = 0; at < SPRITES; at++, attribute += 8) {
        attribute[2] = CELL;
        attribute[6] = CELL;
        if (at < PAIR) {
            attribute[3] = FIRST_SET + falling_places[at];
            attribute[4] = FALLING_X;
            attribute[7] = falling_places[at];
        } else {
            attribute[3] = PETAL_SET;
        }
    }
    for (at = 0; at < PETALS; at++, petal++) {
        petal->x = (uint8_t)(20 + at * 29);
        petal->y = (uint16_t)(at * 27) << 8;
        petal->speed = (uint8_t)(70 + (at * 37) % 90);
        petal->phase = (uint8_t)(at * 11);
    }
    attributes[SPRITES * 8] = HIDE;
}

/* The pair falls a line a frame down the field's column, from the top to the blossoms already
   there, and starts again; the petals move in assembler (vdp.s): SDCC's code took two to three
   times as long. A sprite shows from the line below its Y. */
static void sprites_step(void)
{
    if (++falling > 9 * CELL) {
        falling = 0;
    }
    attributes[0] = FIELD_Y - 1 + falling;
    attributes[8] = FIELD_Y - 1 + CELL + falling;
    petals_move(PETAL_TILE);
    vram_at(0, SPRITE_ATTRIBUTES);
    vram_write(attributes, sizeof attributes);
}

/* ---- The tune ---- */

static void psg(uint8_t number, uint8_t value)
{
    PSG_ADDRESS = number;
    PSG_DATA = value;
}

/* Tone periods for the PSG's 1.7897725 MHz: clock / (16 × f). */
#define D4 381u
#define E4 339u
#define G4 285u
#define A4 254u
#define B4 226u
#define D5 190u
#define E5 170u
#define G5 143u
#define D3 762u
#define G3 571u
#define A3 508u
#define REST 0u

/* The melody and the bass: a period and a length in frames each, the yo scale on D. */
static const uint16_t melody[] = {A4, 16, B4, 16, D5, 32, B4, 16, A4, 16, G4, 32, E4, 16, G4, 16,
                                  A4, 24, B4, 8,  A4, 16, G4, 16, E4, 32, D4, 48, REST, 48};
static const uint16_t bass[] = {D3, 64, G3, 64, A3, 64, D3, 96, REST, 48};

struct voice {
    const uint16_t *notes;
    uint8_t count;
    uint8_t at;
    uint8_t left;
    uint8_t volume;
    uint8_t loud;
};

static struct voice voices[2];

static void voice_step(uint8_t channel, struct voice *voice)
{
    if (voice->left == 0) {
        uint16_t period = voice->notes[voice->at];
        voice->left = (uint8_t)voice->notes[voice->at + 1];
        voice->at += 2;
        if (voice->at == voice->count) {
            voice->at = 0;
        }
        if (period != REST) {
            psg(channel * 2, (uint8_t)period);
            psg(channel * 2 + 1, (uint8_t)(period >> 8));
            voice->volume = (uint8_t)(voice->loud << 2);
        }
    }
    voice->left--;
    /* A plucked string: the volume falls by one step every four frames. */
    if (voice->volume) {
        voice->volume--;
    }
    psg(8 + channel, voice->volume >> 2);
}

static void tune_start(void)
{
    voices[0].notes = melody;
    voices[0].count = sizeof melody / sizeof melody[0];
    voices[0].loud = 13;
    voices[1].notes = bass;
    voices[1].count = sizeof bass / sizeof bass[0];
    voices[1].loud = 10;
    psg(7, 0xBC); /* tones on A and B, no noise; port A in, port B out as the MSX wants */
}

/* ---- The proof ---- */

void main(void)
{
    uint8_t at, frame = 0;
    const uint8_t *text = texts;

    __asm__("di");
    if (!v9968()) {
        message("HiraHira needs the V9968 (MSX2++).");
    }
    screen(MSX_ID & 0x80);
    load_palette(0, palette_bytes, sizeof palette_bytes);
    load_palette(SPRITE_ENTRY, sprite_palette, sizeof sprite_palette);
    mark(LOAD_START);
    vram_at(0, 0);
    rom_to_vram(PAINTING_BANK, PAINTING_ADDRESS, PAINTING_LENGTH);
    vram_at(1, (SHEET_Y - 256) * 256);
    rom_to_vram(SHEET_BANK, SHEET_ADDRESS, SHEET_LENGTH);
    sprites_start();
    for (at = 0; at < FIELD_BLOSSOMS * 3; at += 3) {
        blossom(field_blossoms[at + 2], FIELD_X + field_blossoms[at] * CELL,
                FIELD_Y + field_blossoms[at + 1] * CELL);
    }
    blossom(next_places[0], NEXT_X, NEXT_Y);
    blossom(next_places[1], NEXT_X, NEXT_Y + CELL);
    for (at = 0; at < TEXTS; at++, text += 5) {
        stamp(0, TEXT_MASK_X, text[4], text[0], text[1], text[2], text[3]);
    }
    wait_command();
    mark(LOAD_END);
    reg(1, 0x62); /* screen on, vertical blank interrupt */
    tune_start();

    for (;;) {
        __asm__("ei\n\thalt\n\tdi");
        mark(FRAME_START);
        sprites_step();
        mark(PETALS_END);
        voice_step(0, &voices[0]);
        voice_step(1, &voices[1]);
        mark(FRAME_END);
        /* Every 16 frames one blossom is drawn again over itself, as the game will draw the
           pair it lays: the same bytes, but the command engine's time is measured. */
        if ((++frame & 15) == 0) {
            mark(STAMP_START);
            blossom(next_places[0], NEXT_X, NEXT_Y);
            wait_command();
            mark(STAMP_END);
        }
        /* And, eight frames later, a whole cell copied over itself with HMMM, the fastest copy:
           what a cell that needs no mask would cost. */
        if ((frame & 15) == 8) {
            mark(CELL_START);
            copy(FIELD_X, FIELD_Y + 11 * CELL, FIELD_X, FIELD_Y + 11 * CELL, CELL, CELL, HMMM);
            wait_command();
            mark(CELL_END);
        }
    }
}
