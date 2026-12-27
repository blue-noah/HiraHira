# The openMSX script of `make timeline` (msx/Makefile): where the time goes, from the power on to a game.
#
# The ROM is the published one. It has no log of its own: at each phase it calls mark(what), a routine that
# only returns (msx/hirahira-msx/src/start.s, lib.rs for the numbers), and this script stops there and asks
# the emulated machine what time it is. So the telemetry costs the game a call a phase.
#
# A line a phase, in build/timeline.txt and on the terminal, as the Amiga's:
#
#   HH <milliseconds from the power on> <phase> [key=value ...]
#
# - bytes: what the phase has brought from the ROM to the VRAM;
# - ram: the code and the variables in the RAM, all placed when the ROM is linked: there is no heap;
# - stack_free: the bytes between them and the stack that it has never touched, up to then;
# - vram: what of the 256 KB is in use;
# - rom, code, far, data: once, the ROM, its code, that of the far bank, the drawings and the sounds;
# - skipped, shown: the frames of the machine that went by without a new one of the game, and the game's, since
#   the last such line, without the changes of season, which stop the game.
#
# The game is the reference game, for TICKS ticks (6000 if it is not in the environment).

set throttle off
set channel [open build/hirahira-game.map]
set map [read $channel]
close $channel
proc symbol {name} {
    if {![regexp "(\[0-9A-F\]{8})\\s+$name\\s" $::map -> address]} {
        puts stderr "timeline.tcl: $name is not in build/hirahira-game.map"
        exit 1
    }
    return 0x$address
}
set channel [open build/assets/assets.rs]
set assets [read $channel]
close $channel
proc bytes {name} {
    regexp -line "const $name: Part = .*length: (\\d+)" $::assets -> length
    return $length
}

set last_tick [expr {[info exists ::env(TICKS)] ? $::env(TICKS) : 6000}]
set log [open build/timeline.txt w]
proc say {phase args} {
    set line [string trimright "HH [format %.0f [expr {1e3 * [machine_info time]}]] $phase [join $args]"]
    puts $::log $line
    puts stderr $line
}

# The memory. Below the stack the RAM is filled with a value that is unlikely there, to see how far it goes.
set heap [symbol s__HEAP]
set ram [expr {[symbol l__BSS] + max(0, [symbol s__GSINIT] - 0xC000)}]
set FILL 0xA5
proc paint {} {
    set free [expr {[reg SP] - 16 - $::heap}]
    debug write_block memory $::heap [string repeat [format %c $::FILL] $free]
}
proc memory {} {
    set at $::heap
    while {[peek $at] == $::FILL} { incr at }
    return "ram=$::ram stack_free=[expr {$at - $::heap}] vram=$::vram"
}
# The screen and the tables of the sprites.
set SCREEN [expr {256 * 212 + 1024}]
set vram 0

set rate [expr {[string match *_EU_* [machine_info config_name]] ? 50 : 60}]
set drawn 0
set shown 0
set skipped 0
proc say_skipped {} {
    if {$::shown} { say frames skipped=$::skipped shown=$::shown [memory] }
    set ::shown 0
    set ::skipped 0
}

set buttons 11
proc next_buttons {} {
    set x $::buttons
    set x [expr {($x ^ ($x << 13)) & 0xFFFFFFFF}]
    set x [expr {$x ^ ($x >> 17)}]
    set x [expr {($x ^ ($x << 5)) & 0xFFFFFFFF}]
    set ::buttons $x
    return [expr {$x & 0xFF}]
}

set ticks 0
set pages 0
set menu 0
set heard 0
debug set_bp [symbol _mark] {} {
    switch [reg A] {
        32 {
            say first-code rom=[file size build/hirahira-game.rom] code=[expr {[symbol l__CODE] + 0}] \
                far=[expr {[symbol l__DATA] + 0}] data=[file size build/assets/data.bin]
            paint
        }
        33 {
            set ::vram [expr {$::SCREEN + [bytes SPLASH] + [bytes SPRITES]}]
            say first-picture bytes=[expr {[bytes SPLASH] + [bytes SPRITES] + [bytes FADES]}] [memory]
        }
        34 {
            incr ::vram [expr {3 * [bytes SPRITES] + [bytes MENU]}]
            say loader-end bytes=[expr {3 * [bytes SPRITES] + [bytes MENU]}] [memory]
        }
        35 {
            # The next one takes the place of the loader's picture, and then of the season that has gone.
            if {!$::pages} { incr ::vram 65536 } elseif {$::pages == 1} { incr ::vram [expr {65536 - [bytes SPLASH]}] }
            incr ::pages
            say season-ready bytes=65536 [memory]
        }
        36 { say_skipped; say season-change }
        37 { say season-changed [memory]; set ::drawn 0 }
        16 {
            if {!$::menu} {
                set ::menu 1
                say pond-ready [memory]
                after time 0.5 { keymatrixdown 8 1 }
                after time 0.7 { keymatrixup 8 1 }
            }
        }
        1 { say game-start; set ::drawn 0 }
        2 {
            debug write_block memory [symbol _GAME_SEED] [binary format i 2026]
            debug write memory [symbol _GAME_RULES] 1
        }
        4 { incr ::ticks }
        5 {
            set now [machine_info time]
            if {$::drawn} {
                incr ::shown
                incr ::skipped [expr {max(0, round(($now - $::drawn) * $::rate) - 1)}]
            }
            set ::drawn $now
        }
        6 { if {$::ticks >= $::last_tick} { say_skipped; say end [memory]; close $::log; exit } }
        238 { say panic; close $::log; exit 1 }
    }
}
debug set_bp [symbol _pressed] {} { reg A [next_buttons] }

# The first note: a key of the OPLL pressed, or a volume of the PSG.
proc hear {} {
    if {!$::heard} { set ::heard 1; say first-sound }
}
set opll 0
debug set_watchpoint write_io 0x7C {} { set ::opll $::wp_last_value }
debug set_watchpoint write_io 0x7D {} { if {$::opll >= 0x20 && $::opll <= 0x28 && $::wp_last_value & 0x10} hear }
set psg 0
debug set_watchpoint write_io 0xA0 {} { set ::psg $::wp_last_value }
debug set_watchpoint write_io 0xA1 {} { if {$::psg >= 8 && $::psg <= 10 && $::wp_last_value & 0x1F && $::menu == 0} hear }
say power-on
after time 900 { say too-slow; close $::log; exit 1 }
