# Tools

The **Tools** page collects helpers by kind. Any tool can be pinned to **Quick access** at the
top of the page, or pinned to the left navigation as its own item.

## Media

- **Screenshot**: browse your VRChat photos with the details VRChat and the app saved in them
  (world, instance, who was there). Year and month folders run from oldest to newest.
  Drag a screenshot in or run a metadata search. Keyboard
  shortcuts work in the details view (see
  [LAYOUT_AND_APPEARANCE.md](LAYOUT_AND_APPEARANCE.md#keyboard-shortcuts)). You can favorite,
  copy and delete screenshots, add a frame to one or several, and **send screenshots to Discord**
  through webhooks you set up (stored only on this PC), choosing what details to include and
  the image quality. Right-click a photo in the library, in the image search results or in the
  details view for all of its actions: favorite, **Copy Image**, **Save Image As...** (a copy of
  the original file, details included), **Export Without Metadata**, frame, send to Discord,
  upload to your VRChat gallery, **Show in Folder**, **Copy File Path** and delete.
  **Export Without Metadata** saves a new copy without the world, instance and player details,
  as a full-size PNG or JPG, or as a JPG whose long edge is 3840, 2560 or 1920 pixels; sizes
  that are not smaller than the photo are grayed out, and the original is not changed. The
  details view has the same choices under the **Save or Export** button. Click a world's name
  under a photo or in the search results table to open that world. Albums group screenshots by world or by people; the **People** albums are
  split into **Friends**, **Former friends** and **Others**. **External folders** adds other
  photo folders (an archive drive, for example) to the library. Their photos are marked
  **External** and are read-only: the app does not delete them. A folder that is inside or
  contains the VRChat photos folder is not used, and an unplugged or unreachable folder shows
  as **Offline** with its photos kept in the list. If a folder syncs with OneDrive or another
  cloud drive, scanning it downloads all of its photos to the PC. A folder can be removed even
  while a scan runs. Search and the library buttons sit in the page's title row.
  **Fill in missing players** adds player lists from your local game history to photos that
  have none. Pick the main screenshot folder or an external one (with **Include subfolders**
  if you like) and the account whose history to use; photos without an author are recorded as
  taken by that account. **Check photos** matches each photo's capture time to the visit you
  were in, and lists what can be updated and what is skipped and why (no game history for that
  time, capture time unknown, already has players, taken by an account not on this PC, not a
  PNG, damaged). History exists only if VRCX-0-Nanashi was running when you took the photo, or
  if it was imported from VRCX or VRCX-0. Nothing changes until you confirm. Updating writes
  into the original PNG files, keeping their file dates; each photo is saved as soon as it is
  done, and **Stop** keeps the ones already updated. Both the check and the update can be
  stopped. Players added this way are marked **Inferred from history** in the details.
- **Gallery**: your VRChat photos, profile icons and prints. Upload (Ctrl+V pastes an image),
  crop, select and delete. Favorite prints show a star.
- **Inventory**: your emojis, stickers, items and cosmetics. **Redeem** takes a code VRChat
  gave you and adds its item. **Check free items** looks at the VRChat store once and offers to
  claim free items you do not own yet, like **Check now** in Settings (see
  [NOTIFICATIONS_AND_VR.md](NOTIFICATIONS_AND_VR.md#free-store-items)). Items that need a code
  are not in the store's list; use **Redeem** for those. **Find codes** looks for codes on the
  web with the search engines you choose in Settings > Integrations > Code Search; until you
  choose one it only offers to open that setting. It can open a search in your browser (of
  VRChat's official posts, or the whole web), or search inside the app and point out words that
  look like codes, with **Copy** and **Redeem** (which asks first). Codes found on the web are
  often expired, already used or not meant to be shared; VRChat decides whether one works. You
  can also ask the AI Assistant to search the web for codes when **Allow web search** is on in
  Settings > AI. **Redeem** takes several codes at once, separated by commas; they are redeemed
  one at a time, 3 seconds apart, at most 20 at a time, and it stops if VRChat says too many
  requests.

The **Screenshot Helper** (Settings > Media) writes the world, instance and players into each
new screenshot's metadata, can rename the file to include the world, and can copy the new
screenshot to the clipboard. Settings > Media can also save spawned prints, placed stickers and
spawned emoji to your VRChat Pictures folder, remove the white border from prints, and
auto-delete your oldest non-favorite prints on VRChat when you have more than a limit (30 to 60).

## Social Automation

- **Status Schedule**: rules that change your status, status message, pronouns or any mix of
  them during a time window, on chosen days (or every day). Rules can run only while you are in
  game, and can restore your previous values when the window ends. Same start and end time
  keeps a rule active all day. Turning a rule off discards its saved values and leaves
  your current status in place. Other enabled rules can still change it.
- **Instance Rules**: change your status, status message or pronouns depending on the instance,
  world or friends you are with, with priorities (high, medium, low) when several rules match.
  A rule can also require VR or desktop mode (**Playing in**) and specific worlds (**Only in
  these worlds**, by world ID). **Match** picks whether all of these conditions must hold or
  any one is enough; **Instance types** always apply either way, so a Join Me rule stays limited
  to the instance types you picked. Status messages and pronouns are limited to 32
  characters.
- **Invite Request Auto-Reply**: automatically invite allowlisted favorite friends who request an
  invite, optionally only in certain statuses, with a message slot of your choice. Your current
  instance still has to allow invites.
- **Follow Links**: rules for who your app invites when they send you a request invite: must be
  your friend, age verified (or age verified as 18+), a member of one of up to 8 of your groups,
  or any mix of these. Every check reads fresh data from VRChat; anything VRChat does not show
  (a hidden age status, a private member list) counts as a no. **Copy link** makes a page on your
  History Sync website with **Join**, **Request an invite**, **Open profile** and **Open in
  VRCX-0-Nanashi** buttons. It never shows your location, and everything in it stays in the
  link. In the viewer's app, Join asks first, then sends them an invite to your instance if
  they can see it and VRChat lets them in, or a request invite otherwise; Request an invite
  asks first too. **Opt in by boop** shows an emoji: people
  who pass a rule and boop you with it get an invite each time you move, until they boop you
  with **Stop** (which cancels at once), you pick a new emoji, you clear opt-ins, or the chosen
  number of hours (1 to 168, default 24) passes without an invite. An optional Thumbs Up boop
  confirms the opt-in.
  **Live location links** show your current world and instance to anyone with the link, with a
  Join in VRChat button, optionally behind a password. They need no account. The location is
  encrypted with a key that only exists in the link, so the History Sync server stores data it
  cannot read. Invite and invite+ instances are never shown, the page says when your PC has not
  updated it for 10 minutes, and a link stops a day after its last update. Up to 5 links; turn
  one off or delete it to stop sharing.
- **Party**: groups of people who stay together. Each party has its own emoji, and **Boop
  members to confirm** boops the members with it. You only follow members who booped you with
  that emoji, and a Stop boop undoes it. When a confirmed member moves (in **Only the leader**
  mode, only the leader), the app sends you an invite to their instance if VRChat lets you join
  it, or asks them for an invite if it is invite-only, and their app answers. In game you still
  click the invite; with **Launch VRChat to follow when it is closed** on, the app starts
  VRChat straight into their instance instead. **Guests** do not need the app: their request
  invites are answered, and they get an invite when you move only after booping you with the
  party emoji. **Copy link** shares the party; opening it in the app asks before joining.
- **Limits** for Follow Links and Party cannot be changed: at most 20 automatic invites and 30
  rule checks per hour, one unasked invite per person per move, a 2-minute pause between
  follows, and a 5-minute pause for all of it whenever VRChat answers that the app is sending
  too much. Request invites, boops and location updates may only work between friends; that is
  VRChat's rule.

## VRChat & System

- **VRChat Config**: edit VRChat's configuration file (cache size and location, and other
  options). If `config.json` cannot be read, the dialog says why and turns saving off so your
  settings are not overwritten. Use **Open Folder** to fix the file, then **Retry**.
- **VRChat Log Viewer**: read VRChat's own output logs live, filtered by level, category and
  text.
- **Launch Options**: VRChat launch arguments the app uses when it starts VRChat.
- **App Launcher**: start other apps when VRChat starts, in VR, desktop or both, every time or
  only if not already running, after a delay, with arguments, optionally as administrator; and
  either keep them running or close them when VRChat closes. Shortcuts in the app's startup
  folder start with VRChat too, like VRCX's startup folders (VRCX's own folder can be read as
  well). Steam App IDs are supported.
- **VRChat Registry Backup**: back up and restore VRChat's settings stored in the Windows
  registry. The app keeps expired automatic backups until it saves a replacement.
- **AI Connections**: the AI services the AI Assistant and translation use. See
  [AI_ASSISTANT.md](AI_ASSISTANT.md).
- **AI Assistant**: opens the assistant.
- **Chatbox**: see below.

## Chatbox

We recommend [VRCOSC](https://github.com/VolcanicArts/VRCOSC) for a more capable chatbox,
with chatbox animations, per-avatar profiles and a modular OSC system. Tools > Chatbox
shows this recommendation at the top, with a **Get VRCOSC** button that opens its GitHub page.

The built-in Chatbox shows information in VRChat's in-game chatbox over OSC, or sends
messages you type. The page has two columns: the status pages on one side, and the message
box, AFK and heart rate modules on the other. Each module can be collapsed, and a collapsed
module shows whether it is on.

**Send to VRChat**, the switch at the top of the page, gates everything the Chatbox sends:
status pages, typed messages, AFK text and heart rate avatar parameters. It is off until you
turn it on, including for setups made before the switch existed, and while it is off nothing
reaches VRChat.

- **Status pages**: build one or more pages of lines from text and values: the time, what you
  are playing (track, title, artist, with a maximum length), how long you have been playing,
  CPU, GPU, RAM and VRAM use and temperatures, and more, with styles and symbols. Pages rotate
  every few seconds; lines whose values are unavailable are hidden. An in-game preview shows
  what others will see and the character count. The track comes from the system's media
  controls on Windows, supported players on macOS, and players with MPRIS support on Linux.
  When a song names no artist, the album artist is shown instead.
- **Type and send**: type a message and send it, optionally translated first (check the
  translation, then send) or **shortened with AI** to fit the character limit. Save messages as
  quick phrases. A typing indicator can show while you type, and the notification sound can
  play when you send.
- **AFK**: switch to an AFK text, optionally showing how long you have been away, by hand or
  automatically when you take off your headset (off by default; needs the wrist overlay or HMD
  notifications on).
- **Heart rate**: **Source** chooses where the reading comes from. With **Bluetooth**,
  **Connect** pairs a standard Bluetooth heart rate device (chest straps and
  armbands, Garmin, COROS, Huawei, Amazfit, Xiaomi Smart Band 10 and more; turn on heart rate
  broadcast on the device). With **Pulsoid**, the reading comes from your
  [Pulsoid](https://pulsoid.net/) account, so devices that work with the Pulsoid app work too,
  including Apple Watch and Galaxy Watch; keep Pulsoid open and sending your heart rate.
  **Sign in to Pulsoid** opens Pulsoid's page in your browser; allow access there and heart
  rate connects automatically afterward (**Open the page again** reopens it if you closed
  it). Once signed in, **Sign in again** switches accounts and **Sign out** forgets the
  sign-in. If Pulsoid stops accepting the sign-in, the card asks you to sign in again. The
  Pulsoid sign-in is stored obfuscated on this PC and is never part of Settings Sync. The
  card shows the device and the current reading in bpm. Insert
  the `{heartrate}` value into a status line to show it in the chatbox. With **Send to avatar
  parameters** on (the default) and Send to VRChat on, the reading is also sent as avatar
  parameters: by default the common `HR` and `isHRBeat` names (Pulsoid and many Booth
  prefabs), plus VRCOSC's `VRCOSC/Heartrate/...` names. The settings button next to it opens
  **Avatar parameters**, where you choose the names for
  the heart rate (Int, beats per minute), heartbeat (Bool, on briefly with every beat),
  connected (Bool, on while readings come in) and heart rate ratio (Float, 0-1, heart rate
  divided by 240) parameters. Separate several names with commas, leave a field empty to
  stop sending it, or use **Reset** to go back to the defaults. VRCOSC's names are always
  sent and are not affected by these settings. Some devices connect to
  only one thing at a time, so a phone app may disconnect. The paired device and the chosen
  source belong to this PC and is never part of Settings Sync. On macOS the system asks for Bluetooth access the
  first time.
- The chatbox pauses while VRChat is not running or game isolation is on. **OSC connection**
  sets the **Address** and **Port** OSC messages go to.
- **Status bar toggle**: on PCs where the app can watch the game, a Chatbox button in the
  status bar shows whether the Chatbox is on, paused or AFK. Click it to turn Send to VRChat
  on or off; right-click it to turn the status display or individual pages on or off, go AFK,
  or open the Chatbox page.

The AI Assistant can also send chatbox messages and change these settings, but only after you
approve each request.

## Groups

- **Calendar**: upcoming events from your groups.
- **My Groups**: your owned and joined groups, invitations and requests, and blocked groups.
  **Group by** sorts the list by ownership or by visibility (Shown to Everyone, Shown to
  Friends, Hidden). Select groups to choose who sees each one on your profile or to leave
  them. **Reorder** sets the order VRChat shows them in: drag groups or move them to the top or
  bottom (while searching, only top and bottom), then click **Done** to save. Changes made
  while VRChat runs may be overwritten when the game exits.
- **Group Moderation**: members, bans, invites and join requests for groups you manage. The
  group list on the left can be resized and searched, and shows each group's number of
  pending join requests (refresh them with the button above the list). A group join
  request notification has **Open moderation**, which opens that group here.

## Data

- **Backup & restore**: back up and restore your VRCX-0-Nanashi data, on demand or on a
  schedule, and restore with one click. Automatic backups can run every 1-30 days and keep
  the newest backup plus 1-29 older backups, up to 30 total.
- **VRChat Registry Backup** (above).
- **Discord Names**: find the Discord usernames your VRChat friends list in their profiles.
- **Export Local Notes to VRChat**: copy your local notes into VRChat's own notes, which
  hold up to 256 characters. Longer notes are cut without splitting an emoji.
- **Export Friends List** and **Export My Avatars**: save them as files.

Settings > Advanced > Export & import data exports all of your data and imports or restores it,
including data from VRCX or VRCX-0.

## Folders

Open the VRChat photos folder, the Steam screenshots folder, the VRChat data folder, the
VRCX-0-Nanashi data folder and the VRChat crash dumps folder.

## Other

- **Message Templates**: edit your invite and request message slots.
- **My Reports**: reports you submitted to VRChat.
- **Purchase History**: items you bought and your VRChat Credits activity.
- **VRChat Announcements**: VRChat's help articles and the Quick Menu and loading screen banners
  it shows in the game, read from VRChat. Help articles expand to their full text, images,
  videos and links; disabled, expired and scheduled ones are marked.
