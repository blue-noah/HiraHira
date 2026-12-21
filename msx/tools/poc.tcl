# The openMSX script of `make check` (msx/Makefile): it runs a proof of concept, takes the
# screenshots, records the tune and measures in emulated time how long each piece of work takes.
#
# POC in the environment names the run: poc11 (SCREEN 11) or poc8 (SCREEN 8) on the V9968, or
# refused, a ROM on a machine without the V9968, which must show its message in SCREEN 0.
#
# The proof calls mark(what) (msx/poc/vdp.s) around its work, with `what` in A: 1 and 2 around the
# loading, 3 and 4 around the work of a frame (the sprites and the tune), 5 and 6 around a blossom
# drawn by the command engine, waiting for it to end; 7 between the sprites and the tune; 8 and 9
# around a whole cell copied with HMMM. A breakpoint on mark() notes the time.
#
# Run from msx/, after `make poc`. It writes build/shots/$POC-*.png, build/$POC-tune.wav and
# build/$POC-timing.txt; for refused, build/shots/refused.png and build/refused.txt.

# Without vsync openMSX does not wait for the display, which may be asleep.
set vsync off
set poc $::env(POC)

# The VDP's ID, from S#1.
proc vdp_id {} { expr {([debug read "VDP status regs" 1] >> 1) & 0x1F} }

if {$poc eq "refused"} {
    after time 5 {
        screenshot -raw build/shots/refused.png
        set file [open build/refused.txt w]
        puts $file [format "refused on %s: VDP ID %d, text mode %d" [machine_info config_name] [vdp_id] \
            [expr {([vdpreg 1] & 0x10) != 0}]]
        close $file
        exit
    }
    return
}

# VRAM accesses that come too fast are lost, as on a real MSX, and counted.
set too_fast_vram_access real
set ::too_fast 0
proc too_fast_access {args} { incr ::too_fast }
set too_fast_vram_access_callback too_fast_access

set map [open build/$poc.map]
set text [read $map]
close $map
if {![regexp {([0-9A-F]{8})\s+_mark\s} $text -> address]} {
    puts stderr "poc.tcl: _mark is not in build/$poc.map"
    exit 1
}
set ::marks {}
debug set_bp 0x$address {} { lappend ::marks [list [reg A] [machine_info time]] }

after time 3 { record start -audioonly build/$poc-tune.wav }
after time 6 {
    screenshot -raw -no-sprites build/shots/$poc-screen-raw.png
    screenshot -raw build/shots/$poc-sprites-1.png
}
after time 6.1 { screenshot -raw build/shots/$poc-sprites-2.png }
after time 6.2 { screenshot -raw build/shots/$poc-sprites-3.png }
after time 9 { record stop }

# The durations between each mark `from` and the next mark `to`, in seconds.
proc spans {from to} {
    set spans {}
    set start {}
    foreach mark $::marks {
        lassign $mark what time
        if {$what == $from} { set start $time }
        if {$what == $to && $start ne {}} { lappend spans [expr {$time - $start}]; set start {} }
    }
    return $spans
}

proc line {file name spans frame} {
    if {![llength $spans]} { puts $file [format "%-28s none" $name]; return }
    set sorted [lsort -real $spans]
    set total 0.0
    foreach span $spans { set total [expr {$total + $span}] }
    set mean [expr {$total / [llength $spans]}]
    puts $file [format "%-28s %5d times  mean %8.1f µs  max %8.1f µs  (%5.1f%% of a frame)" \
        $name [llength $spans] [expr {$mean * 1e6}] [expr {[lindex $sorted end] * 1e6}] \
        [expr {100.0 * [lindex $sorted end] / $frame}]]
}

after time 10 {
    # The frame period, from one start of a frame's work to the next.
    set starts {}
    foreach mark $::marks { if {[lindex $mark 0] == 3} { lappend starts [lindex $mark 1] } }
    set frame [expr {([lindex $starts end] - [lindex $starts 0]) / ([llength $starts] - 1)}]
    set file [open build/$poc-timing.txt w]
    puts $file [format "%s on %s, VDP ID %d, R#20 %02Xh: a frame every %.2f ms (%.2f Hz)" $poc \
        [machine_info config_name] [vdp_id] [vdpreg 20] [expr {$frame * 1e3}] [expr {1.0 / $frame}]]
    line $file "load (screen off)" [spans 1 2] $frame
    line $file "frame: sprites and tune" [spans 3 4] $frame
    line $file "  the pair and 8 petals" [spans 3 7] $frame
    line $file "  the tune, two PSG voices" [spans 7 4] $frame
    line $file "one blossom" [spans 5 6] $frame
    line $file "one cell, HMMM" [spans 8 9] $frame
    puts $file "VRAM accesses too fast: $::too_fast"
    close $file
    exit
}
