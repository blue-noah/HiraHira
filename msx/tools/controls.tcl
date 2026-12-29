# openMSX's script for `make keys-check`: presses every key of the MSX's keymap (build/assets/keys.txt, made from
# hirahira_controls) and every contact of the joystick in the real ROM, and reads what each one does.
#
# It prints the events as the timeline does, `HH <milliseconds> <event> [key=value ...]`: buttons held=, pause on=,
# sound on=, menu open=, settings open=, day open=, question open=, row at=. And for each key what it had to do and did. The keyboard's matrix
# is pressed as a hand would; the contacts of the joystick, which openMSX has none of without a real one, are
# changed where the ROM has just read them (_contacts, game.s).
#
# Run from msx/, after `make game`. It writes build/controls.txt: its last line says "tried" only if the run
# has come to its end, and make then looks in it for every key of keys.txt.

set vsync off
set throttle off

proc read_all {path} { set channel [open $path]; set text [read $channel]; close $channel; return $text }
set map [read_all build/hirahira-game.map]
proc symbol {name} { regexp "(\[0-9A-F\]{8})\\s+$name\\s" $::map -> address; return 0x$address }

set report [open build/controls.txt w]
set wrong 0
set tried 0
# What has happened since the last key went down.
set events {}
proc event {name args} {
    lappend ::events [string trimright "$name [join $args]"]
    puts $::report [string trimright "HH [format %.0f [expr {1e3 * [machine_info time]}]] $name [join $args]"]
}

set held 0
set contacts 0
set row -1
debug set_bp [symbol _contacts] {} { reg A [expr {[reg A] & ~$::contacts}] }
debug set_bp [symbol _pressed] {} {
    if {[reg A] != $::held} { set ::held [reg A]; event buttons held=$::held }
}
debug set_bp [symbol _mark] {} {
    set what [reg A]
    # The row is noted at every frame.
    if {$what >= 0x40 && $what < 0x48} {
        if {$what != $::row} { set ::row $what; event row at=[expr {$what - 0x40}] }
    } else {
        switch $what {
            1 { event game open=1 }
            16 { event menu open=1; set ::row -1 }
            17 { event scores open=1 }
            18 { event question open=1; set ::row -1 }
            19 { event resumed }
            20 { event pause on=1 }
            21 { event sound on=1 }
            22 { event sound on=0 }
            23 { event settings open=1; set ::row -1 }
            24 { event day open=1; set ::row -1 }
            238 { event PANIC; stop "a panic" }
        }
    }
}

proc finish {} {
    puts $::report "$::tried keys and contacts tried, $::wrong wrong"
    close $::report
    exit
}
# The run ends before its time, and the last line is not that of `finish`.
proc stop {why} {
    puts $::report "WRONG stopped by $why after $::tried keys and contacts"
    close $::report
    exit
}

proc rest {seconds} { after time $seconds [info coroutine]; yield }
# Holds a key, `key <row> <bit>`, or a contact, `contact <bit>`, and waits for `wanted`: whether it came.
proc press {what wanted} {
    set ::events {}
    lassign $what kind one two
    if {$kind eq "key"} { keymatrixdown $one [expr {1 << $two}] } else { set ::contacts [expr {1 << $one}] }
    rest 0.12
    if {$kind eq "key"} { keymatrixup $one [expr {1 << $two}] } else { set ::contacts 0 }
    for {set wait 0} {$wait < 40 && $wanted ni $::events} {incr wait} { rest 0.1 }
    rest 0.1
    return [expr {$wanted in $::events}]
}
proc check {name what wanted} {
    incr ::tried
    if {[press $what $wanted]} { puts $::report "ok $name: $wanted" } else {
        incr ::wrong
        puts $::report "WRONG $name: $wanted did not come, but: [join $::events {, }]"
    }
}

# Holds the joystick's contacts of `moments`, each a number of seconds and the bits held from then on, and
# waits for `wanted`; or, if it is `never <event>`, looks that the event does not come.
proc gesture {name moments wanted} {
    incr ::tried
    set ::events {}
    foreach {seconds bits} $moments { set ::contacts $bits; rest $seconds }
    set ::contacts 0
    if {[lindex $wanted 0] eq "never"} {
        rest 1
        set right [expr {[lrange $wanted 1 end] ni $::events}]
    } else {
        for {set wait 0} {$wait < 40 && $wanted ni $::events} {incr wait} { rest 0.1 }
        set right [expr {$wanted in $::events}]
    }
    rest 0.1
    incr ::wrong [expr {!$right}]
    puts $::report "[expr {$right ? {ok} : {WRONG}}] $name: $wanted, with [join $::events {, }]"
}
# The two buttons of the joystick, alone and together.
set FIRST 0x10
set SECOND 0x20
set BOTH 0x30
# A game played with the joystick alone: every place must have a way out.
proc without_a_keyboard {} {
    gesture "both buttons" [list 0.12 $::BOTH] "pause on=1"
    gesture "both buttons again" [list 0.3 $::BOTH] resumed
    gesture "which turn nothing" {0.1 0} "never buttons held=12"
    gesture "the first button, then the second" [list 0.05 $::FIRST 0.12 $::BOTH] "pause on=1"
    # A finger may leave before the other.
    gesture "the second, then the first" [list 0.05 $::SECOND 0.1 $::BOTH 0.3 $::FIRST] resumed
    if {[lsearch -regexp $::events {^buttons held=[1-9]}] >= 0} { incr ::wrong; puts $::report "WRONG the buttons that resume turn the pair" }
    gesture "the second button, then the first" [list 0.05 $::SECOND 0.12 $::BOTH] "pause on=1"
    gesture "the first button does nothing in the pause" [list 0.6 $::FIRST] "never resumed"
    gesture "a touch of the second does nothing either" [list 0.1 $::SECOND] "never question open=1"
    gesture "the second button held" [list 0.4 $::SECOND] "question open=1"
    gesture "the second button stays" [list 0.12 $::SECOND] "pause on=1"
    gesture "the question again" [list 0.4 $::SECOND] "question open=1"
    gesture "both buttons stay, though the first would leave" [list 0.05 $::FIRST 0.12 $::BOTH] "pause on=1"
    gesture "both buttons after it" [list 0.12 $::BOTH] resumed
    gesture "a button held long, then the other" [list 0.3 $::FIRST 0.2 $::BOTH] "never pause on=1"
    gesture "a button after the other" [list 0.05 $::FIRST 0.05 0 0.05 $::SECOND] "never pause on=1"
    gesture "both buttons, to leave" [list 0.12 $::BOTH] "pause on=1"
    gesture "the second button held, to leave" [list 0.4 $::SECOND] "question open=1"
    gesture "the first button leaves" [list 0.12 $::FIRST] "menu open=1"
    foreach step {"row at=1" "row at=2" "row at=3"} { gesture "down" {0.12 2} $step }
    gesture "the scores" [list 0.12 $::FIRST] "scores open=1"
    gesture "back from the scores" [list 0.12 $::SECOND] "menu open=1"
    gesture "up" {0.12 1} "row at=2"
    gesture "the settings" [list 0.12 $::FIRST] "settings open=1"
    gesture "back from the settings" [list 0.12 $::SECOND] "menu open=1"
    foreach step {"row at=1" "row at=0"} { gesture "up" {0.12 1} $step }
}

# The keys that take the game from a place to another; each is itself tried below.
set ESC {key 7 2}
set RETURN {key 7 7}
set UP {key 8 5}
set DOWN {key 8 6}
set YES {key 5 6}
set NO {key 4 3}
proc to_menu {} { press $::ESC "question open=1"; press $::YES "menu open=1" }
proc to_game {} { press $::RETURN "game open=1" }

# What a key does in a game. The bits are those of the core's Buttons.
proc in_game {name what action place} {
    switch $action {
        Move { check $name $what "buttons held=[lindex $::BITS(Move) $place]" }
        RotateClockwise - RotateCounterClockwise - SoftDrop { check $name $what "buttons held=$::BITS($action)" }
        OpenMenu - Quit { check $name $what "question open=1"; press $::NO resumed }
        Pause {
            check $name $what "pause on=1"
            # Nothing else goes on with the game.
            press $::RETURN resumed
            if {"resumed" in $::events} { incr ::wrong; puts $::report "WRONG Return ends the pause" }
            check "$name again" $what resumed
        }
        Sound { check $name $what "sound on=0"; check "$name again" $what "sound on=1" }
        default { incr ::wrong; puts $::report "WRONG $name: the script does not know $action" }
    }
}
# What a key does in the menu, which has the blossom on its first row, and leaves it so.
proc in_menu {name what action place} {
    switch $action {
        ChooseRow {
            if {$place} { check $name $what "row at=1"; press $::UP "row at=0" } else {
                press $::DOWN "row at=1"
                check $name $what "row at=0"
            }
        }
        ChangeValue {
            press $::DOWN "row at=1"
            press $::DOWN "row at=2"
            press $::RETURN "settings open=1"
            press $::DOWN "row at=1"
            press $::DOWN "row at=2"
            check $name $what "sound on=0"
            check "$name again" $what "sound on=1"
            press $::ESC "menu open=1"
            press $::UP "row at=1"
            press $::UP "row at=0"
        }
        Confirm { check $name $what "game open=1"; to_menu }
        Back {
            press $::DOWN "row at=1"
            press $::RETURN "day open=1"
            check $name $what "menu open=1"
            press $::UP "row at=0"
        }
        Sound { check "$name in the menu" $what "sound on=0"; check "$name again" $what "sound on=1" }
        default { incr ::wrong; puts $::report "WRONG $name: the script does not know $action" }
    }
}

# hirahira_core's Buttons.
array set BITS {Move {1 2} RotateClockwise 4 RotateCounterClockwise 8 SoftDrop 16}
proc run {} {
    set keys {}
    foreach line [split [string trim [read_all build/assets/keys.txt]] \n] { lappend keys $line }
    while {"menu open=1" ni $::events} { rest 0.1 }
    rest 0.5
    to_game
    foreach line $keys {
        lassign $line scope action place name row bit
        if {$scope in {Game Everywhere}} { in_game "$name to $action" "key $row $bit" $action $place }
    }
    # A new game, before the pairs that nobody moves fill the field.
    to_menu
    to_game
    # The joystick's contacts: down, left, right and the buttons; up does nothing in a game.
    in_game "joystick down" {contact 1} SoftDrop 0
    in_game "joystick left" {contact 2} Move 0
    in_game "joystick right" {contact 3} Move 1
    in_game "joystick's first button" {contact 4} RotateClockwise 0
    in_game "joystick's second button" {contact 5} RotateCounterClockwise 0
    # The pause also gives way to the question, and comes back after a no.
    foreach line $keys { if {[lindex $line 1] eq "Pause"} { set pause "key [lrange $line 4 5]" } }
    press $pause "pause on=1"
    check "Esc in the pause" $::ESC "question open=1"
    check "no in the pause" $::NO "pause on=1"
    press $pause resumed
    foreach line $keys {
        lassign $line scope action place name row bit
        if {$scope ne "Question"} continue
        press $::ESC "question open=1"
        if {$action eq "No"} { check "$name to $action" "key $row $bit" resumed } else {
            check "$name to $action" "key $row $bit" "menu open=1"
            to_game
        }
    }
    to_menu
    foreach line $keys {
        lassign $line scope action place name row bit
        if {$scope eq "Menu" || $action eq "Sound"} { in_menu "$name to $action" "key $row $bit" $action $place }
    }
    in_menu "joystick up" {contact 0} ChooseRow 0
    in_menu "joystick down" {contact 1} ChooseRow 1
    in_menu "joystick left" {contact 2} ChangeValue 0
    in_menu "joystick right" {contact 3} ChangeValue 1
    in_menu "joystick's first button" {contact 4} Confirm 0
    in_menu "joystick's second button" {contact 5} Back 0
    to_game
    without_a_keyboard
    finish
}
coroutine main run
after time 600 { stop "the time" }
