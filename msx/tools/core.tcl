# The openMSX script of `make core-check` (msx/Makefile): it runs the Rust ROM, which plays the
# core's reference game, and writes the fingerprint and how long the ticks take in emulated time.
#
# CORE in the environment names the run: core, on the V9968, or refused, on a machine without it,
# where the ROM must stop before the game with its message in SCREEN 0.
#
# The ROM calls mark(what) (msx/hirahira-msx/src/start.s), with `what` in A: 1 and 2 around the game,
# 3 and 4 around each tick, EEh after a panic. A breakpoint on mark() notes the time.
#
# Run from msx/, after `make core`. It writes build/shots/$CORE.png and build/$CORE.txt.

# As fast as the Mac can, and without waiting for the display, which may be asleep.
set vsync off
set throttle off
set run $::env(CORE)

proc symbol {name} {
    set map [open build/hirahira-core.map]
    set text [read $map]
    close $map
    if {![regexp "(\[0-9A-F\]{8})\\s+$name\\s" $text -> address]} {
        puts stderr "core.tcl: $name is not in build/hirahira-core.map"
        exit 1
    }
    return 0x$address
}

set ::spans {}
set ::begun 0
set ::ended {}
set ::started 0
debug set_bp [symbol _mark] {} {
    switch [reg A] {
        1 { set ::started [machine_info time] }
        2 { set ::ended "played in [format %.1f [expr {[machine_info time] - $::started}]] s" }
        3 { set ::begun [machine_info time] }
        4 { lappend ::spans [expr {[machine_info time] - $::begun}] }
        238 { set ::ended "PANIC" }
    }
}

proc report {} {
    set file [open build/$::run.txt w]
    set id [expr {([debug read "VDP status regs" 1] >> 1) & 0x1F}]
    puts $file "$::run on [machine_info config_name], VDP ID $id, text mode [expr {([vdpreg 1] & 0x10) != 0}]"
    set ticks [llength $::spans]
    if {$::ended ne {}} {
        binary scan [debug read_block memory [symbol _RESULT] 4] iu value
        puts $file "fingerprint [format %08x $value], $ticks ticks, $::ended"
    } else {
        puts $file "no game: $ticks ticks"
    }
    if {$ticks} {
        set total 0.0
        set over 0
        foreach span $::spans {
            set total [expr {$total + $span}]
            if {$span > 1.0 / 60} { incr over }
        }
        set sorted [lsort -real $::spans]
        puts $file [format "a tick: mean %.2f ms, median %.2f ms, max %.1f ms; %d over a frame at 60 Hz" \
            [expr {1e3 * $total / $ticks}] [expr {1e3 * [lindex $sorted [expr {$ticks / 2}]]}] \
            [expr {1e3 * [lindex $sorted end]}] $over]
    }
    close $file
    screenshot -raw build/shots/$::run.png
    exit
}

# The last second at the speed of the machine: at full speed openMSX skips frames, and the screenshot
# would show an old one.
proc finish {} {
    set ::throttle on
    after time 1 report
}
proc poll {} { if {$::ended ne {}} finish else { after time 1 poll } }
if {$run eq "refused"} { after time 5 finish } else { after time 1 poll; after time 900 finish }
