#!/usr/bin/env python3
"""Compares a recording of msx/tools/sound.tcl with the music as the desktop composes it.

    sound.py build/sound-<run> build/assets/score.txt opll|psg

For every season of the recording it looks for each note of the melody at its beat: when it starts,
which gives the tempo, and its pitch; and for the notes of each chord. It needs numpy. It exits
with 0 only if at least 90% of the notes are there, in tune within 25 cents, and the tempo is right
within 1%.
"""

import re
import sys
import wave

import numpy as np

STEP = 0.005


def read_wav(path):
    with wave.open(path) as file:
        rate, channels = file.getframerate(), file.getnchannels()
        samples = np.frombuffer(file.readframes(file.getnframes()), dtype="<i2").astype(float)
    return samples.reshape(-1, channels).mean(axis=1) / 32768, rate


def read_score(path):
    seasons = []
    for line in open(path):
        if line.startswith("season"):
            seasons.append((float(line.split()[2]), []))
        else:
            *chord, melody = map(float, line.split())
            seasons[-1][1].append((chord, melody))
    return seasons


def loudness(samples, rate, start, frequency, count, window=0.06):
    """The level of `frequency` in `count` windows a STEP apart, the first centred on `start`."""
    size = int(window * rate)
    tone = np.hanning(size) * np.exp(-2j * np.pi * frequency * np.arange(size) / rate)
    levels = np.zeros(count)
    for at in range(count):
        first = int((start + at * STEP) * rate) - size // 2
        if first >= 0 and first + size <= len(samples):
            levels[at] = abs(np.dot(samples[first : first + size], tone)) / size
    return levels


def pitch(samples, rate, start, seconds, frequency):
    """How far, in cents, the strongest tone within 80 cents of `frequency` is from it, and how much
    stronger it is than what is 100 to 200 cents away: other notes, or none."""
    part = samples[int(start * rate) : int((start + seconds) * rate)]
    if len(part) < seconds * rate * 0.9:
        return None
    size = 1 << 18
    spectrum = abs(np.fft.rfft(part * np.hanning(len(part)), size))
    cents = 1200 * np.log2(np.maximum(np.arange(len(spectrum)) * rate / size, 1e-3) / frequency)
    near, far = abs(cents) < 80, (abs(cents) > 100) & (abs(cents) < 200)
    best = np.argmax(np.where(near, spectrum, 0))
    return cents[best], spectrum[best] / max(np.median(spectrum[far]), 1e-9)


def main():
    run, score, chip = sys.argv[1:4]
    samples, rate = read_wav(run + ".wav")
    seasons = read_score(score)
    starts = [(float(m[1]), int(m[2])) for m in re.finditer(r"season (\S+) (\d)", open(run + ".txt").read())]
    right = True
    # The loader's theme has had the first 32 beats, for itself.
    beat = 32
    print(f"{run}: peak {abs(samples).max():.2f}, level {np.sqrt((samples ** 2).mean()):.3f}")
    for (start, season), (end, _) in zip(starts, starts[1:]):
        tempo, beats = seasons[season]
        length = 60 / tempo
        beat = (beat + 31) // 32 * 32 % len(beats)
        count = int((end - start) / length + 1e-6)
        onsets, cents, melody, chords, found = [], [], 0, 0, 0
        for at in range(count):
            time = start + at * length
            chord, note = beats[(beat + at) % len(beats)]
            # The chord has risen after two seconds; one cut by the next season is not looked at.
            for tone in chord if chip == "opll" and time + 4 < end else []:
                chords += 1
                heard = pitch(samples, rate, time + 2, 2, tone)
                if heard and abs(heard[0]) < 25 and heard[1] > 5:
                    found += 1
                elif not heard:
                    chords -= 1
            if chip == "psg":
                chord = beats[(beat + at) // 8 * 8 % len(beats)][0]
                tone = chord[[0, 1, 2, 1][at % 4]]
                chords += 1
                heard = pitch(samples, rate, time + 0.05, 0.6, tone)
                found += bool(heard and abs(heard[0]) < 30 and heard[1] > 3)
            if not note:
                continue
            melody += 1
            heard = pitch(samples, rate, time + 0.05, 0.4, note)
            if heard and abs(heard[0]) < 25 and heard[1] > 3:
                cents.append(heard[0])
            levels = loudness(samples, rate, time - 0.2, note, 81)
            rise = levels[8:] - levels[:-8]
            best = np.argmax(rise)
            if levels.max() and rise[best] > 0.4 * levels.max():
                onsets.append((at, time - 0.2 + (best + 4) * STEP))
        beat += count + 1
        x, y = np.array(onsets).T
        # The median of the slopes between any two starts: a note that sounded already, the same as
        # before, or an effect over it may move a start, and with few of them a fit would bend.
        one, two = np.triu_indices(len(x), 1)
        slope = np.median((y[two] - y[one]) / (x[two] - x[one]))
        off = y - slope * x
        off -= np.median(off)
        keep = abs(off) < 0.1
        off = off[keep]
        measured = 60 / slope
        good = (
            len(cents) >= 0.9 * melody and found >= 0.9 * chords and abs(measured / tempo - 1) < 0.01
        )
        right &= good
        print(
            f"  season {season}: {measured:.2f} beats a minute, {tempo:.0f} wanted ({keep.sum()} starts, "
            f"{1e3 * off.std():.0f} ms from regular, {1e3 * abs(off).max():.0f} at most); melody {len(cents)} "
            f"of {melody}, {np.mean(np.abs(cents)):.1f} cents off, {np.abs(cents).max():.1f} at most; "
            f"chords {found} of {chords}" + ("" if good else "  WRONG")
        )
    sys.exit(not right)


if __name__ == "__main__":
    main()
