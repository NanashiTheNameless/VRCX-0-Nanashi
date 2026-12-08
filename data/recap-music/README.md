# Year in review music

Background music for the Activity page's Year in review. These files are not
built into the app: the Data Assets workflow publishes them, with a signed
`recap-music.json` that lists each file's SHA-256, on the `data-assets`
release. The app downloads them only while the recap is open, keeps them in
memory, and drops them when it closes.

Every track must be CC0 (or otherwise free to redistribute as a file). Add a
track by placing it here as `recap-music-<section>.webm` (Opus, leveled to
about -16 LUFS integrated, -1.5 dBTP) and listing it in `tracks.json`.

| Section | Track             | Artist         | License | Source                                           |
| ------- | ----------------- | -------------- | ------- | ------------------------------------------------ |
| opening | Summer Memories   | Juhani Junkala | CC0 1.0 | https://opengameart.org/content/jrpg-pack-4-calm |
| travel  | Meadow Thoughts   | Ecrivain       | CC0 1.0 | https://opengameart.org/content/meadow-thoughts  |
| people  | Childhood Friends | Juhani Junkala | CC0 1.0 | https://opengameart.org/content/jrpg-pack-4-calm |
| photos  | Snowfall (loop)   | Kistol         | CC0 1.0 | https://opengameart.org/content/snowfall         |

The files here are re-encoded and loudness-leveled; the music is otherwise
unchanged. CC0 asks for no credit, but the app names each track while it
plays.
