# 0049. A Mac app without a Developer ID

## Status

Accepted on 27 December 2026.

## Context

The Mac game was only a program to build and start from the terminal. A Mac app needs a bundle, an icon and a signature; to open without warnings on somebody else's Mac it also needs a Developer ID and Apple's notarisation, which ask for a paid developer account. There is none for now.

## Decision

- **`scripts/mac-app.sh` makes `HiraHira.app` and a zip of it** in `target/mac`. The paintings, the fonts and the sounds were already inside the program, so the bundle adds only the icon, `Info.plist` and the licences.
- **Signed "ad hoc"**, the least that Apple silicon accepts.
- **Apple silicon only, macOS 12 or later.**
- **The icon is the site's blossom** on washi, drawn from `web/site/favicon.svg` at every build: no other picture to keep.
- **The program does not name the folders of whoever builds it.** The messages of a panic carry the paths of the sources; they are replaced, and the script stops if the home folder is still there.
- **It is not published**: neither the website nor a release offers it.

## Consequences

- On the Mac that builds it, it opens with a double click. A Mac that downloads it refuses it until its owner allows it in System Settings, Privacy & Security: too much to ask of a visitor, who has the game in the browser.
- With a developer account, what is missing is the signature with the Developer ID, the hardened runtime and the notarisation, in the same script.
- Not tried: another Mac, and any macOS older than 27.
