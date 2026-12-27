#!/usr/bin/env python3
"""Presses every key of the keymap, and every direction and button of the joystick, in the real game
in Copperline, and reads what each did in the marks of the game (hirahira-amiga/src/trace.rs). Then
starts it without HiraHira.dat: it must say so and end.

    keys.py <copperline> <machine.toml> <HiraHira> <game.json> [Kickstart ROM]

The keys come from the website's data, which hirahira_controls writes: a key added there is pressed
here without touching this file, an action that this file does not know is an error.
"""

import difflib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile

# The raw codes of the keys, by the label they have in game.json.
CODES = {
    "←": 0x4F, "→": 0x4E, "↑": 0x4C, "↓": 0x4D, "Esc": 0x45, "Enter": 0x44, "Space": 0x40,
    "A": 0x20, "D": 0x22, "M": 0x37, "N": 0x36, "P": 0x19, "Q": 0x10, "S": 0x21, "W": 0x11,
    "X": 0x32, "Y": 0x15, "Z": 0x31,
}  # fmt: skip
# The keypad's Enter has the label of the other.
KEYPAD_ENTER = 0x43
# hirahira_core::Buttons.
LEFT, RIGHT, CLOCKWISE, COUNTER_CLOCKWISE, DROP = 1, 2, 4, 8, 16
# What this file knows how to try.
ACTIONS = {
    "move", "rotate_clockwise", "rotate_counter_clockwise", "soft_drop", "pause", "open_menu",
    "choose_row", "change_value", "confirm", "back", "yes", "no", "quit", "sound", "service",
}  # fmt: skip


# The title pond, with the sound at its full volume whatever the game was doing when it was left.
POND = ("volume level=4", "pond")
# The card in front during a game: none, the question before leaving, the pause or the menu.
PLAYING, ASKED, PAUSED, MENU = (
    (f"question open={asked}", f"pause on={paused}", f"menu open={menu}")
    for asked, paused, menu in ((0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1))
)


class Script:
    """The keys to press, each at its second, and the marks they must leave."""

    def __init__(self):
        self.at = 0.0
        self.lines = []
        self.expected = []

    def wait(self, seconds, *marks):
        self.expected += marks
        self.at += seconds

    def press(self, code, *marks, after=0.5):
        self.lines.append(f"key-after {self.at:.2f} {code:#x} 120")
        self.wait(after, *marks)

    def push(self, button, *marks, after=0.5):
        self.lines.append(f"joy-after {self.at:.2f} {button} 120")
        self.wait(after, *marks)

    def play(self):
        """From the pond, with Play chosen, to an endless game: the first line of its card."""
        self.press(CODES["Enter"], "panel open=1", after=1)
        self.press(CODES["Enter"], "game", after=9)

    def back(self):
        """The game has been left: the pond again."""
        self.wait(7, *POND)


def joystick(script, blue):
    """The joystick in a game; `blue` is a button that only a CD32 pad has."""
    sticks = {"left": LEFT, "right": RIGHT, "up": CLOCKWISE, "down": DROP, "fire": CLOCKWISE}
    if blue:
        sticks["blue"] = COUNTER_CLOCKWISE
    for button, value in sticks.items():
        script.push(button, f"buttons held={value}", "buttons held=0")


def pad():
    """A CD32 pad in place of the joystick: from the pond to a game with the red button, and all."""
    script = Script()
    script.wait(9, *POND)
    script.push("down", "petal chosen=2")
    script.push("up", "petal chosen=0")
    script.push("red", "panel open=1", after=1)
    script.push("red", "game", after=9)
    joystick(script, blue=True)
    script.press(CODES["Q"], *ASKED, after=1)
    script.press(CODES["Y"], *PLAYING, after=0)
    script.back()
    script.press(CODES["Q"], "end", after=3)
    return script


def scenario(keys):
    codes = {action: [[CODES[key] for key in way] for way in ways] for action, ways in keys.items()}
    for action in ("confirm", "yes"):
        codes[action].append([KEYPAD_ENTER])
    script = Script()
    script.wait(9, *POND)
    # On the pond: the petals are Play, Settings and below Scores, Quit.
    for up, down in codes["choose_row"]:
        script.press(down, "petal chosen=2")
        script.press(up, "petal chosen=0")
    for left, right in codes["change_value"]:
        script.press(right, "petal chosen=1")
        script.press(left, "petal chosen=0")
    script.push("down", "petal chosen=2")
    script.push("right", "petal chosen=3")
    script.push("up", "petal chosen=1")
    for (confirm,), (back,) in zip(codes["confirm"], codes["back"] * 9):
        script.press(confirm, "panel open=1", after=1)
        script.press(back, "panel open=0", after=1)
    script.push("fire", "panel open=1", after=1)
    script.press(codes["back"][0][0], "panel open=0", after=1)
    script.push("left", "petal chosen=0")
    for (sound,) in codes["sound"]:
        script.press(sound, "sound on=0")
        script.press(sound, "sound on=1")
    script.play()
    # In a game: what the pair does is the core's, tested there; here, that the buttons arrive.
    held = {
        "move": (LEFT, RIGHT),
        "rotate_clockwise": (CLOCKWISE,),
        "rotate_counter_clockwise": (COUNTER_CLOCKWISE,),
        "soft_drop": (DROP,),
    }
    for action, buttons in held.items():
        for way in codes[action]:
            if len(way) != len(buttons):
                sys.exit(f"keys.py: {action} has {len(way)} keys, not {len(buttons)}")
            for code, button in zip(way, buttons):
                script.press(code, f"buttons held={button}", "buttons held=0")
    joystick(script, blue=False)
    for (service,) in codes["service"]:
        for page in (1, 2, 0):
            script.press(service, f"service page={page}", after=1)
    for (sound,) in codes["sound"]:
        script.press(sound, "sound on=0")
        script.press(sound, "sound on=1")
    (quit_key,) = codes["quit"][0]
    for (pause,) in codes["pause"]:
        script.press(pause, *PAUSED, after=1)
        script.press(CODES["←"], after=1)
        script.press(quit_key, *ASKED, after=1)
        script.press(codes["no"][0][0], *PAUSED, after=1)
        script.press(pause, *PLAYING, after=1)
    for (no,) in codes["no"]:
        script.press(quit_key, *ASKED, after=1)
        script.press(no, *PLAYING, after=1)
    for index, (yes,) in enumerate(codes["yes"]):
        if index > 0:
            script.play()
        script.press(quit_key, *ASKED, after=1)
        # Yes closes the question, and with it the game.
        script.press(yes, *PLAYING, after=0)
        script.back()
    for (menu,), (back,) in zip(codes["open_menu"], codes["back"] * 9):
        script.play()
        script.press(menu, *MENU, after=1)
        script.press(back, *PLAYING, after=1)
        # From the menu over a pause, back to the pause.
        script.press(codes["pause"][0][0], *PAUSED, after=1)
        script.press(menu, *MENU, after=1)
        script.press(back, *PAUSED, after=1)
        # Every way to its second row, the sound, and every way to change it.
        script.press(menu, *MENU, after=1)
        for up, down in codes["choose_row"]:
            script.press(down)
            script.press(up)
            script.press(down)
            for left, right in codes["change_value"]:
                script.press(left, "sound on=0")
                script.press(right, "sound on=1")
            for (confirm,) in codes["confirm"]:
                script.press(confirm, "sound on=0")
                script.press(confirm, "sound on=1")
            script.press(up)
        # Resume, then the last row: Quit, which asks.
        script.press(codes["confirm"][0][0], *PLAYING, after=1)
        script.press(menu, *MENU, after=1)
        script.press(codes["choose_row"][0][0])
        script.press(codes["confirm"][0][0], *ASKED, after=1)
        script.press(codes["yes"][0][0], *PLAYING, after=0)
        script.back()
    # Today's garden on a machine without a clock: the day, the month and the year, one after the
    # other. Nobody plays: the field fills, the gust carries it away and the pond comes back with the
    # table of the day open.
    script.press(CODES["Enter"], "panel open=1", after=1)
    script.press(CODES["↓"], after=1)
    for _ in range(3):
        script.press(CODES["Enter"], after=1)
    script.press(CODES["Enter"], "today seed=1", "game", after=9)
    script.wait(50, "garden score=1", *POND)
    script.press(codes["back"][0][0], "panel open=0", after=1)
    script.press(quit_key, "end", after=3)
    return script


def play(script, command):
    """Plays the script with Copperline's `command` and compares the marks: how many there were."""
    with tempfile.TemporaryDirectory() as folder:
        steps = os.path.join(folder, "keys.txt")
        with open(steps, "w", encoding="utf-8") as file:
            file.write("\n".join(script.lines) + "\n")
        # The picture ends the run if the game does not leave by itself.
        end = ["--screenshot-after", str(script.at + 5), os.path.join(folder, "end.png")]
        run = subprocess.run([*command, "--script", steps, *end], capture_output=True, text=True, check=False)
    output = run.stdout + run.stderr
    marks = re.findall(
        r"HH \d+ ((?:pond|game|end)(?= |$)|(?:petal|panel|sound|buttons|service|question|pause|today|garden|volume|menu) \w+=\d+)",
        output,
        re.MULTILINE,
    )
    # The seed and the score are numbers of the day: only that they are there.
    marks = [re.sub(r"(seed|score)=\d+", r"\1=1", mark) for mark in marks]
    if not marks:
        sys.exit(f"keys.py: the game left no mark:\n{output[-2000:]}")
    if marks != script.expected:
        changes = difflib.unified_diff(script.expected, marks, "expected", "found", lineterm="", n=2)
        sys.exit("\n".join(["keys.py: the marks are not those of the keymap", *changes]))
    return len(marks)


def another_day(command, game):
    """A garden of 3 February 2027 with its scores is kept, then a garden of the day after is left
    without a score, on a machine without a clock: the scores must still be there."""
    save = struct.pack(">5s3x5IH2B5I", b"HHSV\x02", *[0] * 5, 2027, 2, 3, 5000, 40, 0, 0, 0)
    save = save[:5] + b"\x01\x02\x00" + save[8:]
    print_ = 0x811C9DC5
    for byte in save:
        print_ = (print_ ^ byte) * 0x01000193 & 0xFFFFFFFF
    save += struct.pack(">I", print_)
    keys = ["Enter", "↓", "Enter", "→", "Enter", "Enter", "Enter"]
    steps = [f"key-after {9 + at} {CODES[key]:#x} 120" for at, key in enumerate(keys)]
    steps += [f"key-after {at} {CODES[key]:#x} 120" for at, key in ((26, "Q"), (27, "Y"), (36, "Q"))]
    with tempfile.TemporaryDirectory() as folder:
        for name in ("HiraHira", "HiraHira.gme", "HiraHira.dat"):
            shutil.copy(os.path.join(os.path.dirname(game), name), folder)
        kept, script = os.path.join(folder, "HiraHira.sav"), os.path.join(folder, "keys.txt")
        with open(kept, "wb") as file:
            file.write(save)
        with open(script, "w", encoding="utf-8") as file:
            file.write("\n".join(steps) + "\n")
        command = [os.path.join(folder, "HiraHira") if part == game else part for part in command]
        end = ["--screenshot-after", "42", os.path.join(folder, "end.png")]
        run = subprocess.run([*command, "--script", script, *end], capture_output=True, text=True, check=False)
        with open(kept, "rb") as file:
            after = file.read()
    seed = (2027 * 10000 + 204) * 0x9E3779B1 & 0xFFFFFFFF
    if f"today seed={seed}" not in run.stdout + run.stderr or "program returned 0 " not in run.stdout + run.stderr:
        sys.exit("keys.py: the garden of the other day was not played and left")
    if after != save:
        sys.exit("keys.py: a garden left without a score has cost the scores of another day")


def without_seasons(command, game):
    """Play without HiraHira.dat: the game must end with an error, not wait for ever."""
    with tempfile.TemporaryDirectory() as folder:
        for name in ("HiraHira", "HiraHira.gme"):
            shutil.copy(os.path.join(os.path.dirname(game), name), folder)
        steps = os.path.join(folder, "keys.txt")
        with open(steps, "w", encoding="utf-8") as file:
            file.write("key-after 9 0x44 120\nkey-after 10 0x44 120\n")
        command = [os.path.join(folder, "HiraHira") if part == game else part for part in command]
        end = ["--screenshot-after", "30", os.path.join(folder, "end.png")]
        run = subprocess.run([*command, "--script", steps, *end], capture_output=True, text=True, check=False)
    if "program returned 20 " not in run.stdout + run.stderr:
        sys.exit("keys.py: without HiraHira.dat the game does not end with an error")


def main():
    copperline, machine, game, data, *kickstart = sys.argv[1:]
    with open(data, encoding="utf-8") as file:
        keys = json.load(file)["keys"]["amiga"]
    if unknown := set(keys) ^ ACTIONS:
        sys.exit(f"keys.py: say here what these actions do, or take them off: {sorted(unknown)}")
    command = [copperline, *kickstart, "--config", machine, "--noaudio", "--run-stack", "12288",
               "--run", game, "--exit-on-return"]  # fmt: skip
    for script, options in ((pad(), ["--port2", "cd32"]), (scenario(keys), [])):
        marks = play(script, command + options)
        print(f"keys.py: {len(script.lines)} presses, {marks} marks, all as the keymap says", flush=True)
    without_seasons(command, game)
    print("keys.py: without HiraHira.dat it ends with an error", flush=True)
    another_day(command, game)
    print("keys.py: another day's garden, left without a score, keeps the table")


if __name__ == "__main__":
    main()
