# The openMSX script of `make keep-check` (tools/keep.py runs it): a start of the MSX, from what the cartridge
# has kept to a change to keep.
#
# When the menu shows it writes what the game has recalled; then it puts SCORE of the environment first in the
# table of four blossoms, makes the pace faster in the settings, goes back to the menu, where the game saves,
# looks at the scores and ends. The lines of build/keep.txt are two: the record in the RAM, 256 bytes in
# hexadecimal, when the menu shows and at the end; then how long the flash took, in ms.

set vsync off
set throttle off
set channel [open build/hirahira-game.map]
set ::map [read $channel]
close $channel
proc symbol {name} {
    if {![regexp "(\[0-9A-F\]{8})\\s+$name\\s" $::map -> address]} { puts stderr "keep.tcl: no $name"; exit 1 }
    return 0x$address
}
set ::file [open build/keep.txt w]
proc kept {} { binary scan [debug read_block memory [symbol _KEPT] 256] H* bytes; puts $::file $bytes }
proc press {row bit} { keymatrixdown $row $bit; after time 0.1 "keymatrixup $row $bit" }
proc finish {} {
    kept
    puts $::file [format "%.0f" [expr {1e3 * $::busy}]]
    close $::file
    if {[info exists ::env(SHOT)]} { screenshot -raw build/shots/$::env(SHOT).png }
    exit
}

set ::busy 0.0
debug set_bp [symbol _flash_run] {} {
    set ::since [machine_info time]
    set ::back [debug set_bp [peek16 [reg SP]] {} {
        set ::busy [expr {$::busy + [machine_info time] - $::since}]
        debug remove_bp $::back
    }]
}
set ::begun 0
debug set_bp [symbol _mark] {} {
    if {[reg A] == 16 && !$::begun} { set ::begun 1; after time 0.5 steps }
    if {[reg A] == 238} { puts $::file PANIC; close $::file; exit }
}
proc steps {} {
    kept
    debug write_block memory [expr {[symbol _KEPT] + 16 + 40 * 3}] [binary format i $::env(SCORE)]
    set at 0.0
    # Down twice, Return, down, right, Esc: then down and Return for the scores.
    foreach {row bit} {8 0x40 8 0x40 7 0x80 8 0x40 8 0x80 7 0x04 8 0x40 7 0x80} {
        after time $at "press $row $bit"
        # The flash may take a second.
        set at [expr {$at + ($bit == 4 ? 3.0 : 0.6)}]
    }
    set ::throttle on
    set ::speed 1000
    after time [expr {$at + 0.5}] finish
}
after time 60 { puts $::file "too slow"; close $::file; exit }
