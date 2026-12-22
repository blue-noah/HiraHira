# The openMSX script of `make game-check` (msx/Makefile): it plays the game's ROM.
#
# GAME in the environment names the run:
# - reference: the core's reference game through the ROM's own controls. The script gives the ROM
#   the seed and, at every tick, the buttons (amiga/rust-core); after the last tick the score, the
#   pairs, the seasons and the field must be the Mac's, and every cell on the screen be drawn right;
# - keys: a person's start, with the keys of openMSX's keyboard: the pair must move.
#
# The ROM calls mark(what) (msx/hirahira-msx/src/start.s): 1 when the game starts, 2 when the seed
# is chosen, 3 and 4 around a tick, 5 and 6 around the work of a frame, EEh after a panic; and
# pressed(buttons) (game.s) with the buttons in A.
#
# Run from msx/, after `make game`. It writes build/shots/game-*.png and build/game-$GAME.txt.

set vsync off
set throttle off
set run $::env(GAME)
set too_fast_vram_access real
set ::too_fast 0
proc too_fast_access {args} { incr ::too_fast }
set too_fast_vram_access_callback too_fast_access

set channel [open build/hirahira-game.map]
set ::map [read $channel]
close $channel
proc symbol {name} {
    if {![regexp "(\[0-9A-F\]{8})\\s+$name\\s" $::map -> address]} {
        puts stderr "game.tcl: $name is not in build/hirahira-game.map"
        exit 1
    }
    return 0x$address
}
proc long {address} { binary scan [debug read_block memory $address 4] iu value; return $value }

# The core's xorshift: the buttons of the next tick.
set ::buttons 11
proc next_buttons {} {
    set x $::buttons
    set x [expr {($x ^ ($x << 13)) & 0xFFFFFFFF}]
    set x [expr {$x ^ ($x >> 17)}]
    set x [expr {($x ^ ($x << 5)) & 0xFFFFFFFF}]
    set ::buttons $x
    return [expr {$x & 0xFF}]
}

set ::ticks 0
set ::looks 0
set ::wrong 0
set ::season_seen 0
set ::state start
set ::spans(tick) {}
set ::spans(frame) {}
debug set_bp [symbol _mark] {} {
    switch [reg A] {
        1 { set ::state playing; set ::started [machine_info time] }
        2 { if {$::run eq "reference"} { debug write_block memory [symbol _GAME_SEED] [binary format i 2026] } }
        3 { set ::tick [machine_info time] }
        4 {
            incr ::ticks
            lappend ::spans(tick) [expr {[machine_info time] - $::tick}]
        }
        5 {
            set ::frame [machine_info time]
            # Now and then, and after every change of season, the first time all is drawn
            # and the command engine rests.
            if {$::run eq "reference" && $::state eq "playing" && ![peek [symbol _UNDRAWN]]
                    && !([debug read "VDP status regs" 2] & 1)} {
                set season [long [expr {[symbol _GAME_STATE] + 8}]]
                if {$season != $::season_seen || $::ticks >= 500 * $::looks} {
                    set ::season_seen $season
                    incr ::looks
                    incr ::wrong [wrong_cells]
                }
            }
        }
        6 {
            lappend ::spans(frame) [expr {[machine_info time] - $::frame}]
            if {$::state eq "playing" && $::run eq "reference" && $::ticks >= 20000
                    && ![peek [symbol _UNDRAWN]]} {
                set ::state done
                # The command engine has a moment to end.
                after time 0.05 finish
            }
        }
        238 { set ::state PANIC; after time 0.1 finish }
    }
}
if {$run eq "reference"} {
    debug set_bp [symbol _pressed] {} {
        # The game may play a tick more in its last frame: no buttons then.
        if {$::state eq "start"} { reg A 4 } elseif {$::ticks < 20000} { reg A [next_buttons] } else { reg A 0 }
    }
}

# The 256 bytes of cell (x, y) of the VRAM, with 256 rows a page. "VRAM" would have only 128 KB of it;
# with the sprites of mode 3 the two have the same layout.
proc cell {x y} {
    set bytes {}
    for {set row 0} {$row < 16} {incr row} {
        append bytes [debug read_block "physical VRAM" [expr {($y + $row) * 256 + $x}] 16]
    }
    binary scan $bytes cu* list
    return $list
}

# What the field's cells show, from the top row: 0 nothing, 1 to 6 a blossom, 7 the frosted bud.
proc field {} {
    # The ROM has them from the bottom row.
    binary scan [debug read_block memory [symbol _SHOWN] 72] cu* shown
    set rows {}
    for {set at 66} {$at >= 0} {incr at -6} { lappend rows {*}[lrange $shown $at [expr {$at + 5}]] }
    return $rows
}

# How many of the field's cells differ on the screen from the painting with their blossom on it.
proc wrong_cells {} {
    set wrong 0
    set shown [field]
    # The page of the season that shows: its painting, clean, and its sheet.
    set page [peek16 [symbol _SEASON_ROW]]
    for {set at 0} {$at < 72} {incr at} {
        set x [expr {32 + $at % 6 * 16}]
        set y [expr {10 + $at / 6 * 16}]
        set tile [lindex $shown $at]
        set clean [cell $x [expr {$page + $y}]]
        if {$tile} {
            set stamp [cell [expr {($tile - 1) * 16}] [expr {$page + 212}]]
            set want {}
            foreach under $clean over $stamp { lappend want [expr {$over ? $over : $under}] }
        } else {
            set want $clean
        }
        if {[cell $x $y] ne $want} {
            incr wrong
            puts stderr "tick $::ticks: cell $at is not $tile, page $page"
        }
    }
    return $wrong
}

proc line {file name} {
    set sorted [lsort -real $::spans($name)]
    set count [llength $sorted]
    if {!$count} return
    set total 0.0
    set over 0
    set rate [expr {[string match *_EU_* [machine_info config_name]] ? 50 : 60}]
    foreach span $sorted { set total [expr {$total + $span}]; if {$span > 1.0 / $rate} { incr over } }
    puts $file [format "a %-5s mean %.2f ms, median %.2f ms, max %.1f ms; %d of %d over 1/$rate s" $name \
        [expr {1e3 * $total / $count}] [expr {1e3 * [lindex $sorted [expr {$count / 2}]]}] \
        [expr {1e3 * [lindex $sorted end]}] $over $count]
}

proc finish {} {
    set file [open build/game-$::run.txt w]
    set state [symbol _GAME_STATE]
    puts $file "$::run on [machine_info config_name]: $::state, $::ticks ticks in [format %.1f [expr {[machine_info time] - $::started}]] s"
    puts $file "score [long $state], pairs [long [expr {$state + 4}]], seasons [long [expr {$state + 8}]], field [join [field] {}]"
    puts $file "cells wrong on the screen: [expr {$::wrong + [wrong_cells]}]; VRAM accesses too fast: $::too_fast"
    if {[info exists ::title]} { puts $file [format "the title after %.1f s" $::title] }
    puts $file "looked at [expr {$::looks + 1}] times"
    line $file tick
    line $file frame
    close $file
    set ::throttle on
    after time 1 { screenshot -raw build/shots/game-$::run.png; exit }
}

# A person's game, from the first look of the ROM at the keyboard, when the title shows.
proc keys {} {
    after time 0.5 { screenshot -raw build/shots/game-title.png; keymatrixdown 8 1 }
    after time 0.7 { keymatrixup 8 1 }
    # Left, held: to the first column; then down.
    after time 1.1 { screenshot -raw build/shots/game-start.png; keymatrixdown 8 0x10 }
    after time 1.7 { keymatrixup 8 0x10; screenshot -raw build/shots/game-left.png; keymatrixdown 8 0x40 }
    after time 4.5 { keymatrixup 8 0x40; finish }
}

if {$run eq "keys"} {
    set throttle on
    debug set_bp -once [symbol _pressed] {} { set ::title [machine_info time]; keys }
} else {
    after time 2400 { set ::state "too slow"; finish }
}
