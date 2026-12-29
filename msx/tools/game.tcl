# The openMSX script of `make game-check` (msx/Makefile): it plays the game's ROM.
#
# GAME in the environment names the run:
# - reference: the core's reference game through the ROM's own controls, after "Play" in the menu
#   with the space bar. The script gives the ROM the seed and, at every tick, the buttons (amiga/rust-core); after the last tick the score, the
#   pairs, the seasons and the field must be the Mac's, and every cell on the screen be drawn right;
# - garden: the same with the rules people play by, the garden and the rare blossoms
#   (hirahira_core, game/tests.rs);
# - captures: the same game as this up to the fourth season, for the site's pictures (scripts/msx-site-images.sh):
#   build/shots/game-<season>.png, 0 to 3 from spring, each with the most blossoms its field had;
# - frost: a game with the core's default rules in which frost comes in at tick 2446, the same that changes the
#   season: it ends when that frost has landed. The frame after the mist plays the most ticks at 50 Hz;
# - keys: a person's start, with the keys of openMSX's keyboard: the pair must move;
# - menu: a game, the question answered "No" and then "Yes", the sound off and on, the scores and
#   back, a game until there is a score, and the scores again, with the keyboard, also with keys
#   held too long. The pairs fall by the reference game's buttons. Every step must show what it
#   should;
# - back: a game with the core's default rules, whose seasons are short, left in the second season: the menu must
#   have spring's sprites again, as its painting.
#
# The ROM calls mark(what) (msx/hirahira-msx/src/start.s): 1 when the game starts, 2 when the seed
# is chosen, 3 and 4 around a tick, 5 and 6 around the work of a frame, 7 and 8 around the sounds,
# 10h to 13h when the menu, the scores and the question show and when the game goes on, EEh after a
# panic; and pressed(buttons) (game.s) with the buttons of the game in A.
#
# Run from msx/, after `make game`. It writes build/shots/game-*.png and build/game-$GAME.txt.

set vsync off
set throttle off
set run $::env(GAME)
# The ticks with buttons, and those at which the run ends once all is drawn.
array set ::lengths {reference {20000 20000} garden {20000 20100} frost {2492 2492}}
set too_fast_vram_access real
set ::too_fast 0
proc too_fast_access {args} { incr ::too_fast }
# The V9968 is the machine's VDP, or a second one on a cartridge (-ext HRA_V9968).
set vdp [expr {"V9968 VRAM" in [debug list] ? "V9968" : "VDP"}]
# All its VRAM: the other view has only 128 KB of it, laid out in the same way.
set vram [expr {$vdp eq "V9968" ? "physical V9968 VRAM" : "physical VRAM"}]
# The screenshots show the cartridge's picture; it can be chosen only once the machine runs.
if {$vdp eq "V9968"} { after time 1 { catch { set ::videosource V9968 } } }
set $vdp.too_fast_vram_access_callback too_fast_access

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

# The tables of sprites that began to show in the middle of the picture: what moves would show twice.
set ::torn 0
debug set_watchpoint write_mem [symbol _HIDDEN_TABLE] {} {
    set line [machine_info ${::vdp}_msx_y_pos]
    if {$::begun && $line >= 0 && $line < 212} { incr ::torn; puts stderr "tick $::ticks: sprites changed at line $line" }
}

# The lists of sprites that the V9968 does not end where the game does: what comes after is of older frames
# and would show again. An end is Y = 216 with its high bits too.
set ::endless 0
set ::given {}
debug set_bp [symbol _sprites_out] {} {
    set ::given [list [expr {([peek [symbol _HIDDEN_TABLE]] & 0x3F) << 8 | 0xC000}] [expr {([peek [symbol _SPRITES_AT]] + [reg DE]) / 8}]]
}
proc look_at_end {} {
    if {$::given eq {}} return
    lassign $::given table count
    binary scan [debug read_block $::vram $table 512] cu* list
    set at 0
    while {$at < 64 && ([lindex $list [expr {8 * $at}]] != 216 || [lindex $list [expr {8 * $at + 1}]] & 3)} { incr at }
    if {$at != $count} { incr ::endless }
}

set ::ticks 0
set ::looks 0
set ::cells_wrong 0
set ::season_seen 0
set ::begun 0
set ::look 0
set ::field_wrong {}
set ::started 0
# What has been on the screen, in order.
set ::shown {}
set ::row -1
set ::result {}
set ::state start
set ::spans(tick) {}
set ::spans(frame) {}
set ::spans(sound) {}
debug set_bp [symbol _mark] {} {
    switch [reg A] {
        16 {
            lappend ::shown menu
            # The run counts its time from the menu: the BIOS takes longer at 50 Hz.
            if {!$::begun} { set ::begun 1; after time 0.5 begin }
        }
        17 { lappend ::shown scores }
        18 { lappend ::shown question }
        19 { lappend ::shown resumed }
        23 { lappend ::shown settings }
        24 { lappend ::shown day }
        25 { lappend ::shown ended }
        64 - 65 - 66 - 67 { set ::row [expr {[reg A] - 64}] }
        37 { incr ::painted }
        1 { lappend ::shown game; set ::painted 0; set ::state playing; set ::started [machine_info time] }
        2 {
            if {$::run ni {keys today}} { debug write_block memory [symbol _GAME_SEED] [binary format i [expr {$::run eq "frost" ? 2092 : 2026}]] }
            # The reference game has the core's default rules, the others the players'.
            if {$::run in {reference frost back}} { debug write memory [symbol _GAME_RULES] 1 }
        }
        3 { set ::tick [machine_info time] }
        4 {
            incr ::ticks
            lappend ::spans(tick) [expr {[machine_info time] - $::tick}]
        }
        5 {
            set ::frame [machine_info time]
            look_at_end
            set ::sounds 0.0
            set idle [expr {!([debug read "$::vdp status regs" 2] & 1)}]
            # Now and then, and after every change of season, the first time all is drawn
            # and the command engine rests.
            if {$::run in {reference garden frost} && $::state eq "playing" && $idle && ![peek [symbol _UNDRAWN]]} {
                set season [long [expr {[symbol _GAME_STATE] + 8}]]
                if {$season != $::season_seen || $::ticks >= 500 * $::looks} {
                    set ::season_seen $season
                    incr ::looks
                    incr ::cells_wrong [wrong_cells]
                }
            }
            if {$::run eq "captures" && $::state eq "playing" && $idle && ![peek [symbol _UNDRAWN]]} capture
            # Between two frames the field must be whole, once the command engine has ended.
            if {$::look && $idle} { lappend ::field_wrong [wrong_cells] }
        }
        6 {
            lappend ::spans(frame) [expr {[machine_info time] - $::frame}]
            lappend ::spans(sound) $::sounds
            if {$::state eq "playing" && $::run in {reference garden frost}
                    && $::ticks >= [lindex $::lengths($::run) 1]
                    && ![peek [symbol _UNDRAWN]]} {
                set ::state done
                # The command engine has a moment to end.
                after time 0.05 finish
            }
        }
        7 { set ::sound [machine_info time] }
        8 { set ::sounds [expr {$::sounds + [machine_info time] - $::sound}] }
        238 { set ::state PANIC; after time 0.1 finish }
    }
}
if {$run in {reference garden frost captures}} {
    debug set_bp [symbol _pressed] {} {
        # The game may play a tick more in its last frame: no buttons then.
        if {$::run eq "captures" || $::ticks < [lindex $::lengths($::run) 0]} { reg A [next_buttons] } else { reg A 0 }
    }
}

# The 256 bytes of cell (x, y) of the VRAM, with 256 rows a page.
proc cell {x y} {
    set bytes {}
    for {set row 0} {$row < 16} {incr row} {
        append bytes [debug read_block $::vram [expr {($y + $row) * 256 + $x}] 16]
    }
    binary scan $bytes cu* list
    return $list
}

# What the field's cells show, from the top row: 0 nothing, 1 to 6 a blossom, 7 the frosted bud, 14 the
# rare blossom: the result has it as e.
proc field {} {
    # The ROM has them from the bottom row.
    binary scan [debug read_block memory [symbol _SHOWN] 72] cu* shown
    set rows {}
    for {set at 66} {$at >= 0} {incr at -6} { lappend rows {*}[lrange $shown $at [expr {$at + 5}]] }
    return $rows
}

# A picture of the season at its fullest, a moment after the pair that filled it has landed.
set ::fullest {-1 0}
set ::painted 0
proc capture {} {
    set season [lindex [stored] 2]
    set full [llength [lsearch -all -not -integer [field] 0]]
    if {$season > 3} { set ::state done; after realtime 1 exit; return }
    # The count changes before the painting does.
    if {$season != $::painted} return
    if {$season != [lindex $::fullest 0]} { set ::fullest [list $season 0] }
    if {$full > [lindex $::fullest 1]} {
        set ::fullest [list $season $full]
        # At full speed the emulator draws few frames, and the picture would be an old one.
        set ::speed 400
        set ::throttle on
        after time 0.3 [list shoot $season $full]
    }
}
# Not if that pair has ended the season, and the mist is already there.
proc shoot {season full} {
    if {[lindex [stored] 2] == $season && [llength [lsearch -all -not -integer [field] 0]] >= $full} {
        screenshot -raw build/shots/game-$season.png
    }
    set ::throttle off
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
        # Bent by the wind (crates/hirahira_assets, BENT).
        set bent [expr {$tile & 16}]
        set tile [expr {$tile & 15}]
        set clean [cell $x [expr {$page + $y}]]
        if {$tile} {
            lassign [expr {$bent ? [lindex {{224 0} {240 0} {208 16} {224 16} {240 16} {96 16}} [expr {$tile - 1}]] : [list [expr {($tile - 1) * 16}] 0]}] from row
            set stamp [cell $from [expr {$page + 212 + $row}]]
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

# The end of the keys' run, once all is drawn and the command engine rests.
proc finish_drawn {} {
    if {[debug read "$::vdp status regs" 2] & 1 || [peek [symbol _UNDRAWN]]} { after time 0.002 finish_drawn } else { finish }
}

proc finish {} {
    set file [open build/game-$::run.txt w]
    set state [symbol _GAME_STATE]
    puts $file "$::run on [machine_info config_name]: $::state, $::ticks ticks in [format %.1f [expr {[machine_info time] - $::started}]] s"
    puts $file "score [long $state], pairs [long [expr {$state + 4}]], seasons [long [expr {$state + 8}]], field [join [lmap tile [field] {format %x [expr {$tile & 15}]}] {}]"
    puts $file "cells wrong on the screen: [expr {$::cells_wrong + [wrong_cells]}]; VRAM accesses too fast: $::too_fast"
    puts $file "sprites changed inside the picture: $::torn"
    puts $file "lists of sprites without their end: $::endless"
    puts $file "looked at [expr {$::looks + 1}] times"
    line $file tick
    line $file frame
    line $file sound
    close $file
    set ::throttle on
    after time 1 { screenshot -raw build/shots/game-$::run.png; exit }
}

# The score, the pairs and the seasons as the game last wrote them.
proc stored {} { binary scan [debug read_block memory [symbol _GAME_STATE] 12] iu3 values; return $values }
# A table of the best scores: 0 that of today's garden, then those of 2 to 6 blossoms.
proc best {{table 3}} {
    binary scan [debug read_block memory [expr {[symbol _KEPT] + 16 + 40 * $table}] 40] iu10 values
    return $values
}

proc expect {what is wanted} {
    if {$is ne $wanted} { lappend ::wrong "$what: $is, not $wanted" }
}
proc check {what wanted} { expect $what $::shown $wanted }
proc shot {name} { screenshot -raw build/shots/game-$name.png }

proc conclude {} {
    set file [open build/game-$::run.txt w]
    puts $file "$::run on [machine_info config_name]: [llength $::wrong] steps wrong; VRAM accesses too fast: $::too_fast"
    foreach line $::wrong { puts $file "  $line" }
    if {$::result ne {}} { puts $file $::result }
    close $file
    after realtime 1 exit
}

# The keys as rows and bits of the matrix.
array set ::keys {space {8 0x01} up {8 0x20} down {8 0x40} left {8 0x10} right {8 0x80} esc {7 0x04} return {7 0x80} n {4 0x08}}
proc hold {key} { keymatrixdown {*}$::keys($key) }
proc let_go {key} { keymatrixup {*}$::keys($key) }

# The volumes of the PSG's three voices.
proc volumes {} { return [lmap register {8 9 10} { debug read "PSG regs" $register }] }

# The steps of the menu run: the seconds to wait, then what to do.
set ::steps {
    0   { check "the menu at the start" {menu}; shot title; hold space }
    1   { check "a held key only chooses once" {menu}; let_go space }
    0.5 { check "the game starts when the key is let go" {menu game}; hold esc }
    0.2 { let_go esc }
    0.3 { check "Esc asks" {menu game question}; hold esc }
    0.2 { let_go esc }
    0.3 { check "Esc again goes on" {menu game question resumed}; hold esc }
    0.2 { let_go esc; hold return }
    0.2 { let_go return }
    0.3 { check "Return on Yes leaves" {menu game question resumed question menu}; hold down }
    2   { let_go down; hold return }
    0.2 { let_go return }
    0.3 { check "down stops at the scores" {menu game question resumed question menu scores}; hold esc }
    0.2 { let_go esc }
    0.3 { hold up }
    0.1 { let_go up; set ::shown {}; hold return }
    0.2 { let_go return }
    0.4 { check "Settings" {settings}; hold right }
    0.1 { let_go right }
    0.3 { shot settings-more; hold left }
    0.1 { let_go left }
    0.3 { hold down }
    0.1 { let_go down }
    0.2 { hold down }
    0.1 { let_go down; hold return }
    0.2 { let_go return }
    0.3 { expect "the row of the sound" $::row 2; expect "the sound is off" [volumes] {0 0 0}; shot settings; hold return }
    0.2 { let_go return }
    0.2 { hold esc }
    0.2 { let_go esc }
    0.3 { check "back from the settings" {settings menu}; set ::shown {}; hold down }
    0.1 { let_go down; hold return }
    0.2 { let_go return }
    0.4 { check "Scores" {scores}
          expect "a game without points is not kept" [best] {0 0 0 0 0 0 0 0 0 0}; shot scores-none; hold esc }
    0.2 { let_go esc }
    0.3 { check "back to the menu" {scores menu}; hold up }
    1.2 { let_go up; set ::shown {}; hold space }
    0.1 { let_go space }
    0.3 { check "Play again" {game}; set ::random 1 }
    score { set ::random 0; hold esc }
    0.2 { let_go esc; set ::before [list $::ticks [stored]] }
    3   { check "Esc asks" {game question}; expect "the game waits" [list $::ticks [stored]] $::before; shot leave; set ::look 1; hold down }
    0.1 { let_go down; hold space }
    0.1 { let_go space }
    0.5 { check "No goes on" {game question resumed}
          expect "the game goes on" [expr {$::ticks > [lindex $::before 0]}] 1
          set ::look 0
          expect "the field is back in many frames" [expr {[llength $::field_wrong] > 10}] 1
          expect "the field is back" [lsort -unique $::field_wrong] 0; shot resumed; hold esc }
    0.2 { let_go esc; set ::left [lindex [stored] 0] }
    0.3 { hold space }
    0.1 { let_go space }
    0.3 { check "Yes leaves" {game question resumed question menu}; hold down }
    1.2 { let_go down; hold space }
    0.1 { let_go space }
    0.5 { check "Scores" {game question resumed question menu scores}
          expect "the score is kept" [best] [list $::left 0 0 0 0 0 0 0 0 0]; shot scores; conclude }
}
# The steps of today's garden: with a clock that nobody has set, then with that of the day whose garden the core's
# tests play with the same buttons.
set ::today {
    0   { set_clock 84 1 1; hold down }
    0.1 { let_go down; hold space }
    0.1 { let_go space }
    0.4 { check "Today" {menu day}; expect "a date to set" $::row 0; shot today-unset; hold esc }
    0.2 { let_go esc }
    0.3 { check "Esc goes back" {menu day menu}; set_clock 126 12 27; hold space }
    0.1 { let_go space }
    0.4 { check "Today again" {menu day menu day}; expect "ready to play" $::row 3; shot today; hold space }
    0.1 { let_go space }
    8   { check "it plays" {menu day menu day game}; shot today-game }
    over { check "it ends by itself, and its table shows" {menu day menu day game ended scores}
          set ::result "score [lindex [best 0] 0], pairs [lindex [stored] 1]"
          expect "one score" [lrange [best 0] 1 end] {0 0 0 0 0 0 0 0 0}
          expect "none among the others" [best] {0 0 0 0 0 0 0 0 0 0}; shot today-scores; conclude }
}
# The steps of the way back from another season. The sprites' patterns of a season are 16 KB: bits 3 and 4 of R#6.
proc sprites_season {} { return [expr {[debug read "$::vdp regs" 6] >> 3 & 3}] }
set ::back {
    0   { expect "spring's sprites at the start" [sprites_season] 0; shot back-before; set ::random 1; hold space }
    0.1 { let_go space }
    changed { set ::random 0; expect "summer's sprites in summer" [sprites_season] 1; hold esc }
    0.2 { let_go esc }
    0.5 { hold space }
    0.1 { let_go space }
    3   { check "back in the menu" {menu game question menu}
          expect "spring's sprites in the menu" [sprites_season] 0; shot back; conclude }
}
# The RP5C01's block 0: the year from 1980 too.
proc set_clock {year month day} {
    set year [expr {$year >= 80 ? $year - 80 : $year}]
    set mode 8
    debug write ioports 0xB4 13
    debug write ioports 0xB5 $mode
    foreach {register value} [list 7 $day 9 $month 11 $year] {
        debug write ioports 0xB4 $register
        debug write ioports 0xB5 [expr {$value % 10}]
        debug write ioports 0xB4 [expr {$register + 1}]
        debug write ioports 0xB5 [expr {$value / 10}]
    }
}
# (Not "step": openMSX has one, in the script that also has peek.)
# Does the first of the steps when its time comes, then waits for the next.
proc menu_step {} {
    set ::steps [lassign $::steps wait what]
    if {$wait eq "score" && [lindex [stored] 0] == 0 && $::state ne "PANIC"} {
        set ::steps [linsert $::steps 0 $wait $what]
        after time 0.5 menu_step
        return
    }
    if {$wait eq "over" && "scores" ni $::shown && $::state ne "PANIC"} {
        set ::steps [linsert $::steps 0 $wait $what]
        after time 0.5 menu_step
        return
    }
    if {$wait eq "changed" && !$::painted && $::state ne "PANIC"} {
        set ::steps [linsert $::steps 0 $wait $what]
        after time 0.5 menu_step
        return
    }
    eval $what
    if {[llength $::steps]} {
        set next [lindex $::steps 0]
        after time [expr {$next in {score over changed} ? 0.5 : $next}] menu_step
    }
}

# What the run does from the menu on.
proc begin {} {
    if {$::run in {menu today back}} { menu_step; return }
    hold space
    after time 0.2 { let_go space }
    if {$::run eq "keys"} {
        # Left, held: to the first column; then down.
        after time 0.6 { shot start; hold left }
        after time 1.2 { let_go left; shot left; hold down }
        after time 4 { let_go down; finish_drawn }
    }
}

if {$run eq "keys"} {
    set throttle on
    after time 60 { set ::state "too slow"; finish }
} elseif {$run in {today back}} {
    set ::steps [set ::$run]
    set ::wrong {}
    set ::random 1
    set throttle on
    set speed 1000
    debug set_bp [symbol _pressed] {} { if {$::random} { reg A [next_buttons] } }
    after time 1200 { lappend ::wrong "too slow at $::shown"; conclude }
} elseif {$run eq "menu"} {
    set ::wrong {}
    set ::random 0
    # A picture is of the last frame drawn: at full speed not all of them are.
    set throttle on
    set speed 400
    debug set_bp [symbol _pressed] {} { if {$::random} { reg A [next_buttons] } }
    after time 600 { lappend ::wrong "too slow at $::shown"; conclude }
} else {
    after time 2400 { set ::state "too slow"; finish }
}
