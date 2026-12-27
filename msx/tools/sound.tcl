# The openMSX script of `make sound-check` (msx/Makefile): it records the game's sounds.
#
# SOUND in the environment names the run, which gives build/sound-$SOUND.wav and .txt.
# SOUND_BUTTONS, if set, is a file with a person's game, a line for each change of the buttons:
# their tick and their byte; the recording lasts 60 seconds. Without it no button is pressed, so
# that the music can be told from the effects: the pairs pile up in the middle, a season takes about
# 34 seconds, and after the four seasons the script ends.
#
# The text has the seconds from the start of the recording: `season <s> <season>` when a season's
# music starts; then the shortest time between two writes to the OPLL, in T-states, and the time
# the sounds take.

set renderer none
set throttle off
set ::run $::env(SOUND)
set channel [open build/hirahira-game.map]
set ::map [read $channel]
close $channel
proc symbol {name} {
    if {![regexp "(\[0-9A-F\]{8})\\s+$name\\s" $::map -> address]} {
        puts stderr "sound.tcl: $name is not in build/hirahira-game.map"
        exit 1
    }
    return 0x$address
}
proc now {} { return [expr {[machine_info time] - $::started}] }

set ::game {}
if {[info exists ::env(SOUND_BUTTONS)]} {
    set channel [open $::env(SOUND_BUTTONS)]
    set ::game [read $channel]
    close $channel
}
set ::person [llength $::game]
set ::tick 0
set ::buttons 0
set ::state waiting
set ::text {}
set ::frames {}
set ::events {}
set ::last(address) 0
set ::last(data) 0
set ::gap(address) 1e9
set ::gap(data) 1e9

debug set_bp [symbol _mark] {} {
    switch [reg A] {
        16 {
            # The music has started with the storm of petals, and goes on in the game that the space bar starts.
            after time 0.3 { keymatrixdown 8 1 }
            after time 0.5 { keymatrixup 8 1 }
        }
        1 {
            set ::state playing
            if {$::person} { after time 60 finish }
        }
        2 {
            debug write_block memory [symbol _GAME_SEED] [binary format i 2026]
            # With the core's default rules a full field ends the season: nobody plays for a garden here.
            debug write memory [symbol _GAME_RULES] 1
        }
        5 { set ::sounds 0 }
        7 { set ::from [machine_info time] }
        8 {
            if {![info exists ::sounds]} { set ::sounds 0 }
            set span [expr {[machine_info time] - $::from}]
            if {$::sounds == 0} { lappend ::frames $span } else { lappend ::events $span }
            incr ::sounds
        }
        238 { set ::state PANIC; finish }
    }
}
debug set_bp [symbol _pressed] {} {
    if {$::person} {
        while {[llength $::game] && [lindex $::game 0] <= $::tick} {
            set ::buttons [lindex $::game 1]
            set ::game [lrange $::game 2 end]
        }
        reg A $::buttons
        incr ::tick
    } else {
        reg A 0
    }
}
# The tune's first byte is read from the ROM when a season starts; its number is the offset's.
debug set_bp [symbol _rom_read] {} {
    # The sounds may go on in the next bank, from the start of page 2.
    set offset [expr {([peek [symbol rom_bank]] - $::sounds_bank) * 0x4000 + [reg HL] - $::sounds_at}]
    # The living colours are read in the same way, after them.
    if {$offset >= 0 && $offset < 4 * $::season_bytes && $offset % $::season_bytes == 0} {
        set season [expr {$offset / $::season_bytes}]
        if {![info exists ::started]} {
            set ::started [machine_info time]
            record start -audioonly [pwd]/build/sound-$::run.wav
        }
        set at [now]
        lappend ::text "season $at $season"
        if {!$::person && [llength $::text] == 5} { finish }
    }
}
set channel [open build/assets/assets.rs]
set assets [read $channel]
close $channel
regexp {SOUNDS: Part = Part \{ bank: (\d+), address: (\d+)} $assets -> ::sounds_bank address
regexp {SEASON_SOUNDS: u16 = (\d+)} $assets -> ::season_bytes
set ::sounds_at $address

# The OPLL needs 12 T-states after an address and 84 after a value.
debug set_watchpoint write_io 0x7C {} {
    set span [expr {([machine_info time] - $::last(data)) * 3579545}]
    if {$span < $::gap(data)} { set ::gap(data) $span }
    set ::last(address) [machine_info time]
}
debug set_watchpoint write_io 0x7D {} {
    set span [expr {([machine_info time] - $::last(address)) * 3579545}]
    if {$span < $::gap(address)} { set ::gap(address) $span }
    set ::last(data) [machine_info time]
}

proc line {file name spans} {
    set spans [lsort -real $spans]
    set total 0.0
    foreach span $spans { set total [expr {$total + $span}] }
    puts $file [format "%s: mean %.2f ms, median %.2f ms, 99%% under %.2f ms, max %.1f ms" $name \
        [expr {1e3 * $total / [llength $spans]}] [expr {1e3 * [lindex $spans [expr {[llength $spans] / 2}]]}] \
        [expr {1e3 * [lindex $spans [expr {[llength $spans] * 99 / 100}]]}] [expr {1e3 * [lindex $spans end]}]]
}
proc finish {} {
    record stop
    set file [open build/sound-$::run.txt w]
    puts $file "$::run on [machine_info config_name]: $::state"
    foreach line $::text { puts $file $line }
    if {$::last(data)} { puts $file [format "OPLL: at least %.0f T-states after an address, %.0f after a value" $::gap(address) $::gap(data)] }
    line $file "sound::frame" $::frames
    line $file "sound::hear, a tick with events" $::events
    close $file
    exit
}
after time 900 { set ::state "too slow"; finish }
