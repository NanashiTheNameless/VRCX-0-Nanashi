# Notifications and VR

VRCX-0-Nanashi can tell you about friend activity, invites, things happening in your instance
and more, through several channels at once. Each channel has its own on/off switch, its own
**when to show** condition and its own **filters**, all under **Settings > Notifications** and
**Settings > VR**.

## Channels

| Channel               | Where it shows                                                                   | Settings                          |
| --------------------- | -------------------------------------------------------------------------------- | --------------------------------- |
| Desktop notifications | Your system's notifications                                                      | Notifications > Desktop           |
| Desktop Overlay       | A small window of recent activity on the desktop (Windows only)                  | Notifications > Desktop Overlay   |
| Text-to-Speech        | Read aloud                                                                       | Notifications > Text-to-Speech    |
| Webhooks              | Sent to a URL you choose, such as a Discord webhook                              | Notifications > Webhook           |
| VR overlay apps       | XSOverlay and OVR Toolkit (HUD and wrist), or WayVR on Linux                     | VR > VR Overlay Notifications     |
| HMD notifications     | The app's own cards floating in your headset view                                | VR > HMD Notifications            |
| Wrist overlay feed    | The app's own wrist menu in VR                                                   | VR > Wrist Overlay                |
| In-app                | The Notifications page, the sidebar's Notification Center, tray and taskbar dots | Notifications > In-App Indicators |

Where the user's name has its own place (the wrist feed, the Desktop Overlay, HMD and desktop
notifications), the event text is a short phrase such as **Online** or **In Test World**. Text
read aloud or shown as one line (text-to-speech, XSOverlay, OVR Toolkit and webhooks) uses a
full sentence with the name.

### When to show

Desktop notifications, text-to-speech and VR overlays each have a condition: **Never**,
**Desktop Only**, **In VR**, **Outside VR**, **In VRChat**, **Outside VRChat** or **Always**
(not every channel offers every choice).

### Filters

Each channel has a **Notification Filters** dialog listing every kind of event, grouped:

- **Action Required**: invites, invite requests and their responses, friend requests, boops,
  instance queue ready, instance closed.
- **Current Instance**: players joining, joined and left, and avatar changes in your instance.
- **Friend Activity**: online, offline, location and status changes.
- **Profile Changes**: avatar, display name, trust level and bio changes, new friends and
  unfriends.
- **Group & Social**: group announcements, events created and starting, join approvals,
  invites, join requests and transfer requests.
- **System & Safety**: misc events, external app items, blocked and muted players joining or
  leaving, [safety watchlist](FEATURES.md) matches (watched group, watched avatar, community
  list match, suspicious URL), and assistant reminders.
- **Media**: video playback.

For each event you choose **Off**, **On**, or who it applies to: **Friends**, **All favorites**,
**Selected favorites** (pick favorite groups), or **Everyone in instance**. **Reset** restores
the channel's recommended defaults.

Filters also let you get a notification when a [Saved Group](PAGES.md#favorites) opens a new
instance.

**Test Notification** sends a sample through every channel to check your setup. It skips
filters but respects each channel's switch, condition and Do Not Disturb.

## Free store items

**Free Store Items** (Notifications > In-App Indicators) is off by default. When on, the app
checks VRChat's store a minute after you sign in and then every 3 hours, compares it with your
purchases, and shows a window listing free items you do not own yet. It also sends a normal
notification (**Free store items**) through your notification channels, so you see it while the
app is minimized or you are in VR; turn it off per channel in each channel's filters like any
other notification type. **Claim All** adds them to
your account; nothing is claimed before that. Items VRChat refuses are not offered again, and
**Don't check for free items again** turns the setting off. **Check now**, next to the switch
(also **Check free items** in Tools > Inventory), looks once right away, even while the setting is off, and lists every free item you do not own
yet, including ones offered before.

## Do Not Disturb

Do Not Disturb pauses desktop notifications, text-to-speech, XSOverlay, OVR Toolkit and the
app's HMD notifications. The wrist overlay feed and notification history keep working.
Webhooks keep sending unless **Pause During Do Not Disturb** is on under Webhooks. Options:

- **Turn off when VRChat starts**.
- **Turn on while your status is Do Not Disturb** in VRChat.
- **Don't notify video playback errors** (for example when YouTube won't load) on any channel.

## Desktop notifications

Show friend icons in notifications, choose whether to notify while you are AFK, and pick a
**notification sound**. Nothing plays until you pick one: choose a built-in sound (all public
domain) or your own file. See [FEATURES.md](FEATURES.md) for the built-in sounds.

Instance Queue Ready notifications flash the taskbar and use a different system sound from
other notifications. With **Instance Queue Ready Sound Follows Notification Sound** on (the
default) that sound plays only when the **Notification Sound** switch is on; turn it off to
always play it for queue ready notifications.

## Desktop Overlay

A small window on the desktop that keeps the last 50 activity entries, for people playing in
desktop mode, instead of system notifications. Turn it on or off from the status bar.
Right-click the window for **Always on Top** and **Click-Through**; while Click-Through is on,
turn it off from the tray. Set its background opacity, whether the newest entry is at the top
or bottom, and its own filters. User [badges](BADGES.md#badges-in-vr-and-the-desktop-overlay)
show after names.

Avatars align with the first line of notification text, including entries that
wrap onto multiple lines.

## Text-to-Speech

Reads notifications aloud with a voice and volume you choose, under a when-to-play condition
and its own filters. **Spoken Name** picks whether it says the username, your local note
nickname, or both. **Play Test TTS** checks the voice.

## Webhooks

Sends notifications to a URL, as **Generic JSON** (pick which fields to include: version,
event, category, title, message, user, location, locationId, worldId, worldName, timestamp,
localTime) or as a **Discord** webhook message. It can also tell you when the app cannot
restore a dropped background sign-in. **Send Test Webhook** checks it, and **Delivery status**
shows the last success, the last failure and anything dropped.

**Pause During Do Not Disturb** (off by default) stops notification webhooks while the app's
Do Not Disturb is on. Your VRChat Do Not Disturb status and the privacy lock do not stop
webhooks, and sign-in failure notifications are still sent.

Discord notification titles include the user's name in the event text, even when the embed
also shows it in the author line. Boop titles include the sender's name before the boop text.

How delivery works: only HTTP 2xx counts as success, each attempt times out after 10 seconds,
temporary failures are retried, pending deliveries are kept in memory only (and lost if the
app restarts), and too many queued deliveries may be dropped. Webhook URLs often contain
credentials, so treat yours as a secret.

## VR overlay apps

Send notifications to **XSOverlay** and **OVR Toolkit** (HUD and wrist) while SteamVR runs,
with friend icons, a notification duration and opacity, and their own filters. On Linux the
choices are the app's HMD notifications and WayVR. On macOS, where VRChat has no VR mode, only
XSOverlay is offered; the HMD notifications, wrist overlay and OVR Toolkit settings are hidden.

## HMD notifications

The app's own notification cards in your headset view, drawn natively. Choose when they start
(when SteamVR starts, or when VRChat starts in VR), the position (top, center or bottom), the
style (standard or compact), friend icons, tracker disconnect alerts, how long they stay (1 to
30 seconds) and their opacity. **Left / right offset** and **up / down offset** move them from
the chosen position, and **text size** sets how big they are. Cards fit their text: short
notifications get small cards and long ones wrap onto more lines. User
[badges](BADGES.md#badges-in-vr-and-the-desktop-overlay) show after the name.

With HMD notifications on, a card saying "Notifications will show up here" shows you
where to look. It appears once per SteamVR session, about five seconds after you
put on the headset. If another notification is visible, the card waits for it to clear.

## Wrist overlay

A menu on your wrist in VR, opened with a controller button.

- **Start when** SteamVR starts, or when VRChat starts in VR. **Overlay Button**: grip or menu.
  **Display On**: left, right or both hands.
- **Pages**: the feed, the players in your instance, and the players you have notes on, plus
  what is playing now. Turn pages on or off and set their order; the first page shows each time
  the menu opens. A fourth page, **Subtitles**, is off until you turn it on and lists recent
  [live subtitles](#live-subtitles).
- **Pressing the menu button while it is open** switches to the next page and restarts the
  timer. The menu closes after a configurable time with no interaction (15 seconds by default,
  5 to 255). A short cooldown after opening keeps a double press from skipping a page.
- **Feed order**: newest at the top or bottom; when the feed does not fit, the oldest entries
  are left out.
- The top row shows your devices and battery levels (optionally as percentages), and the
  bottom row the player count, instance time and clock. **Show Seconds** adds seconds to the
  clock and counts the instance and play time to the second while the menu is open. A dark
  background and hiding private worlds are options.
- A status change in the feed shows a colored dot for the new status: green for Active, blue
  for Join Me, orange for Ask Me and red for Busy.
- **Size and placement**: width, maximum height, header, content and footer text size, and
  moving the menu sideways, up or down, out from the wrist, and tilting it, with an anchored
  edge that stays put when the menu grows.
- The wrist feed has its own filters.
- User [badges](BADGES.md#badges-in-vr-and-the-desktop-overlay) show after names on the Feed,
  Players and Notes pages.

## Live Subtitles

**Settings > VR > Live Subtitles** (Windows only, off by default) turns what is said in VRChat
into text. The text shows in the headset and on the **Subtitles** page of the wrist menu, which
you turn on under Wrist Overlay > Pages.

With a downloaded model, the app starts recognizing speech after about 360 milliseconds.
The newest line updates in place as more words come in. A pause ends the line. During
continuous speech, the app finishes a line about every 3.6 seconds. Only finished lines
get voice numbers, go to translation or enter saved history.

Ollama and other servers receive separate clips. During continuous speech, the app
looks for a word break after about 1.2 seconds and sends the clip after about 1.8 seconds
if there is no break. Each part of the audio goes to the service only once. Services
that charge per request or round up short clips may cost more. How soon you see the
words also depends on how fast the model or service responds.

- **What is heard**: only VRChat's own sound, while VRChat is running and Game Isolation is off.
  Your microphone and other programs are never recorded. Sound is never saved. The last 200
  lines of text stay in memory and are gone when you turn subtitles off or close the app,
  unless you save them.
- **Speech recognition**, one of:
    - **On this PC**: pick a model and press **Download**. Nothing is included with the app, and
      nothing is downloaded until subtitles are on and you confirm. The confirmation shows the
      size, license and source of the model and of the program that runs it (llama.cpp or
      whisper.cpp). Every file is checked against a fixed checksum before it is used. The
      program runs only while VRChat is running with subtitles on, and only this PC can reach it.
    - **Ollama**: use an Ollama you already run, with a model that accepts sound.
    - **Server or online service**: pick the **Service**. OpenAI-style covers OpenAI, Groq and
      your own server; Deepgram, ElevenLabs, AssemblyAI, Azure Speech and Google Cloud
      Speech-to-Text have their own formats. Except for OpenAI-style services and Azure, the
      address can stay empty. The sound of every phrase is sent to the service. Addresses
      outside your network must use `https://`. The API key is encrypted on this PC and removed
      when you change the service or address. Google Cloud needs a fixed **Spoken language**.
- **Models**: Cohere Transcribe 2 Nano (the default) is small and knows 14 languages; Cohere
  Transcribe 2 is larger and more accurate. Qwen3 ASR comes in a small and a larger size. The
  Whisper models, from Tiny to Large v3, know about 100 languages and always run on the
  processor. **Use the graphics card** is faster but shares it with VRChat.
- **Spoken language**: detected, or fixed to one language for better results.
- **Tell voices apart** (off by default) puts a number such as **Voice 2** in front of each line.
  It works with every kind of speech recognition. It needs one more download, which you confirm
  first: a small voice model and the program library that runs it. The comparison runs on this
  PC. A number stands for a voice that sounds alike, never for a certain user. Lines shorter
  than about a second get no number, and similar voices, voice changers or people talking at
  once can get a wrong one. Numbers start over in every instance. What a voice sounds like stays
  in memory only; saved lines keep just the number.
- **Headset**: turn it on or off and set the position, text size, opacity, how long a line stays
  (2 to 30 seconds) and whether to show the original, the translation or both. The wrist menu
  has its own choice.
- **Translate subtitles** (off by default) sends the text of each finished phrase to the service
  set up under Settings > Integrations > Translation, which has to be turned on. Text already in
  the target language, or in a language listed under **Do not translate**, keeps only the
  original when the service reports the language it found.
- **Save subtitles** (off by default) keeps the text on this PC, together with the world and who
  was in the instance. It works while you are signed in and in an instance.
    - **Keep for** is a number of hours or days, forever, or **Do not save**. New lines are kept
      7 days unless you change it.
    - **Rules** set another time while a certain user, any friend or anyone your
      safety watchlists flag is there, in instances of a certain group or of any group on your safety watchlist, in a certain world, or in an instance
      type such as Public. A matching rule replaces **Keep for**. When several match, the longest
      one counts, but **Do not save** always wins. To save only what a rule matches, set
      **Keep for** to Do not save.
    - While saving is on, the `...` menus of the user, group and world dialogs have a
      **Subtitle rule** item that adds, changes or removes the rule for that user, group or world.
    - Changes also apply to lines that are already saved, so a shorter time or a new rule can
      delete some; the app asks first. Lines that have run out are deleted while the app runs, also
      while saving is off.
    - **Saved subtitles** shows and searches them (**View**), with a button to delete one line or
      all of them.
- **Downloaded files** lists the models and programs on this PC with a delete button for each.
  Turning subtitles off keeps them.

Loud music and several people talking at once make the text less accurate. VRChat mixes
every voice into one stream, so subtitles never name who is speaking. If the model cannot
keep up, the app drops older queued phrases to catch up. The status shows how many were
skipped. Try a smaller model if this happens often.

Saved subtitles and these settings stay on this PC: neither is part of History Sync or Settings
Sync. A data export you make yourself contains saved subtitles, but not the downloaded files. The AI Assistant can link to them but not change them.

## Overlay Test

**Force Overlay Display** (Settings > VR > Overlay Test) shows a test card on the wrist overlay
and as an HMD notification, so you can check placement, size and opacity in the headset. It
needs SteamVR running and is never saved.

## Reminders

Reminders from the AI Assistant or the Reminders page arrive as **Assistant reminder**
notifications through the same channels and filters. See [PAGES.md](PAGES.md#reminders).
