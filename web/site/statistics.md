# Statistics

To learn how long games last, which machines play them and which browsers cannot, the browser game sends one small anonymous note when its page opens, and one when a game ends or you leave the page. They have no cookie and no identifier: they carry nothing that links two games of yours, or one note to the other, and nothing is stored in your browser for it.

## What the note of a game says

- `platform`: web, desktop, amiga-web or msx-web
- `version`: the game's version
- `minutes`: how long the game was played, rounded to whole minutes
- `seasons`: how many seasons the game reached
- `score`: the score, as a band such as 1000-9999
- `fps`: the median frame rate, as a band such as 50-69
- `gpu_vendor`: the GPU's maker, such as apple or nvidia
- `gpu_arch`: the GPU's architecture, such as rdna-3, never its full name
- `screen`: the screen's long side, as a band such as 1280-1919
- `browser`: the browser's family, such as firefox
- `browser_major`: the browser's major version
- `os`: the system's family, such as macos
- `os_major`: the system's major version, when it is known

## What the note of the page says

- `webgpu`: whether the browser can draw the game: ok, missing, no-adapter or failed
- `screen`: the screen's size, long side first, such as 1512x982
- `pixel_ratio`: how many of the screen's dots make one of those pixels, such as 2
- `language`: the browser's first language, such as it, without the country
- `browser`: the browser's family, such as firefox
- `browser_major`: the browser's major version
- `os`: the system's family, such as ios
- `os_major`: the system's major version, when it is known

Games longer than 600 minutes count as 600. The Amiga and MSX sites send only how long their play pages were looked at: one note when you leave the page, and one more with the minutes since then if you come back to it, marked as more of a visit already counted.

## What it never says

- Your IP address: the server reads the notes and keeps only their fields.
- Your browser's full User-Agent, or your GPU's full name: only the families and major versions above.
- Your initials, your high scores or your settings.

If your browser sends *Do Not Track* or *Global Privacy Control*, none of these notes is sent. The Mac app sends nothing unless you turn on **Statistics** in its menu. The notes are kept for three months, in Cloudflare Workers Analytics Engine. Visits to these pages are another count: Cloudflare Web Analytics counts all of them, without cookies.

This page: <https://hirahira.keepcalm.fun/statistics>
