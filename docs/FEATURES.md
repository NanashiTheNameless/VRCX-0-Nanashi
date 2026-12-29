# What this fork changes

Everything VRCX-0-Nanashi does differently from upstream [VRCX-0](https://github.com/Map1en/VRCX-0).

- [Privacy and network](#privacy-and-network)
- [Sync and sharing](#sync-and-sharing)
- [AI Assistant and reminders](#ai-assistant-and-reminders)
- [Safety](#safety)
- [VR overlay](#vr-overlay)
- [Notifications and media](#notifications-and-media)
- [Interface](#interface)
- [App identity, links and updates](#app-identity-links-and-updates)

## Privacy and network

### No usage telemetry, one anonymous adoption count

Upstream's usage stats, telemetry pings, crash reporting, the in-app feedback form, and community
theme install-count pings and download counts are removed entirely and stay removed.

The only thing this fork reports is an anonymous count of how many installs are in use, which
you can turn off. See [Telemetry](TELEMETRY.md) for exactly what is sent.

### HTTP protocol preference

App-managed HTTP clients try HTTP/3 when a direct HTTPS connection supports it, then HTTP/2.

- **No HTTP/1.1 for sensitive requests.** Requests that carry credentials or personal data
  cannot use HTTP/1.1 with a remote host: VRChat API and images, AI, translation, YouTube
  metadata, avatar search, webhooks and uploads.
- **HTTP/1.1 fallback for credential-free requests.** GitHub downloads (safety-list
  mirrors), safety lists, update checks and the updater (still signature-verified), VRChat
  status, community theme catalog and stats, background image metadata and shared world
  collection reads.
- **Local addresses.** Localhost and private IP addresses can always use HTTP/1.1, including
  local AI services. A local proxy does not exempt a remote destination.
- **Proxies.** Proxy connections use TCP negotiation; HTTP/3 never bypasses a proxy.
- **Retries.** The HTTP layer never replays AI prompts or uploads after a transport failure.
  OpenAI-compatible and Azure OpenAI chat requests are resent up to 3 times when the connection
  cannot be opened, drops before the response arrives (which sends the prompt again), or the
  provider answers 408, 409 or a 5xx error; rate limits (429), quota errors, timeouts and other
  client errors are not retried.
- **Not covered.** WebSocket handshakes and WebView resources retain
  their own protocol handling.

### External avatar counts without install IDs

The user dialog keeps querying the selected external avatar provider for other users'
avatar counts while Remote Avatar Database is enabled. The search needs the viewed author's
public VRChat ID; it never generates or sends an install or tracking ID. Your own avatar
count comes from VRChat. Avatar searches also send no install or tracking ID.

All six supported avatar databases are enabled by default, including AviSeek
(VRChat Legends), NekoSuneVR, and VRCove. Existing off switches and the selected
provider are preserved. Search shows results as providers respond, deduplicates
avatar IDs, and merges complementary metadata for more complete results.
See [External avatar providers](AVATAR_PROVIDERS.md) for privacy, limits, and the
provider investigation.

## Sync and sharing

There are two ways to keep history beyond one PC, and they cannot be on at the same time:

| System                                                                            | Status                                                                                                                                                          |
| --------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [History sync (RemoteSync)](#history-sync-remotesync-off-by-default)              | **Preferred.** This fork's own system: end-to-end encrypted, shared between your PCs, and the one that gets new work. Use this unless you have a reason not to. |
| [Self-hosted Recorder](#self-hosted-recorder-experimental-from-this-forks-builds) | Upstream's system, kept for people who already depend on it. Experimental, and not where this fork's effort goes.                                               |

### History sync (RemoteSync), off by default

Under Settings > Sync Options, pair this PC with a RemoteSync server (the official one or your
own) to keep an end-to-end encrypted copy of your history there and share it between your PCs.

Status, bio, pronouns, display name, bio links, profile pictures, profile decorations,
badges, tags, age verification and avatar cloning have independent recording and sync
choices under Settings > Social > Profile History. Recording defaults off; syncing defaults on for each field and still requires
History Sync to be enabled and paired. A user's **Profile History** tab shows observed changes
with before and after values. These choices also control existing status and bio history.
The app also keeps each friend's last seen full-profile details on this PC, so after a
restart **Load friend details** only fetches friends whose full profile was never loaded
(plus the bios of friends not checked in the last 12 hours, as upstream does).
See [Profile History](PROFILE_HISTORY.md).

Automatic recording is limited to friends, players currently in your instance, and your
own profile. Opening another user's profile allows that observation without starting
ongoing tracking after they leave.

**Refresh all friend profiles**, in the arrow menu of the **Load friend details** button on
the Friends page and beside **Refresh friends list** in the bottom-right sidebar settings
popover, fetches fresh profile data for the entire friend roster, including profiles whose
details were already loaded or cached. It asks for confirmation first. Requests run one at a time, at least half a second apart, with long
rate-limit backoff that honors VRChat's retry delays. A 5-minute cooldown follows completion
or cancellation, with a countdown on both buttons. **Load friend details** itself, which
only fetches friends whose full profile was never loaded or whose bio is due a check, also asks for confirmation and
has its own 1-minute cooldown; the two cooldowns are separate.

The server collector records the same profile fields using its own copy of the primary
PC's recording and sync choices. The primary PC is the selected Server deduplication
device; its next History Sync updates the collector without changing other PCs' choices.

- **Your key stays yours.** The key is created on your PC, never sent to the server, and shown
  to you as a recovery string. You can move the key to another device.
- **History that is synced.** Friend feed, friend log, your own profile changes, avatar wear
  log and game log. The same event recorded by two PCs is kept once. A change that this PC
  and the collector noticed at different times is also kept once, with the time this PC
  recorded: up to 10 minutes apart for location, status, avatar and online/offline, and up to
  30 days apart for bio, your own profile, and friend log entries (new friend, unfriend,
  display name, trust level). A change that really happened again is kept.
- **Other data that is synced.** Memos, notes, favorites, moderation entries, notifications,
  avatar history and tags, profile bios and the mutual friends graph. The later edit wins and a
  deletion on one PC reaches the others.
- **Local history is safe.** Nothing on the server can delete local history.
  Stopping or restarting the server collector keeps its older synced history
  available to paired PCs.
- **Automatic sync.** Pushes and pulls changes on a configurable 1 to 60 minute interval, and
  can be set to wait while VRChat is open.
- **One PC merges.** You can choose one paired PC to merge and deduplicate the server copy;
  other PCs only upload and download changes. All PCs must use an app version that supports
  this selection. The selected PC uploads a complete merged snapshot before the server removes
  older chunks, and a failed upload leaves those chunks in place.
- **Settings sync.** You can sync non-secret app preferences too; this is on by default and can
  be changed under Settings > Sync Options. Credentials, device-specific paths, the adoption
  count switch, the Lock, VRChat launch options, the Integration API and other state tied to
  one PC stay local. "Settings to sync" opens a dialog that picks what each PC exchanges:
  choose a group on the left, then turn off the whole group or single settings, listed by the
  name they have in the app, or by a plain name for saved view state such as table filters.
  Categories keep application behavior, appearance, layout, history, favorites, instance
  defaults, avatar search, media, notifications, overlays, safety, automation, Discord and
  AI Assistant preferences together. Existing exclusions are preserved when categories change.
  Changes apply on Save. A setting that is off keeps its value on that PC and is left alone
  on the server, so other PCs can still share it. The choice is per PC and is not synced.
  Settings that point at a local favorite group (sidebar, feed columns, auto-accept invites,
  notification filters, presence rules, custom badge rules, the selected favorites group)
  travel with the group's name, because each PC numbers its own groups, and point at the
  group of the same name on the other PC. Until that PC has the group, the reference waits for
  it. Renaming a group counts as changing those settings, so the new name reaches other PCs.
- **Manage it.** See and sign out connected clients, and delete the server copy, from the same
  settings page.

History sync and the Self-hosted Recorder cannot be on at the same time. History sync is the
preferred one.

### Server and website checks

Settings > Sync Options shows whether the server is the official instance and whether its
website runs the official unmodified code. Either check failing shows a warning that explains
the risk; neither blocks use, so self-hosted servers keep working.

### RemoteSync relay links

World, avatar, and instance dialogs can copy links through `vrcx.namelessnanashi.dev/open/...`.

- World and avatar previews stay in the URL fragment, so preview details are not sent to the
  website.
- Plain VRChat links remain available.
- The legacy `open.vrcx-0.dev` relay host is not accepted.

### Follow links, live location links and parties

Tools > Follow Links and Tools > Party (see [TOOLS.md](TOOLS.md)) are this fork's own.

- Follow links and parties act only through VRChat's own request invites, invites and boops,
  so VRChat itself says who asked; the app checks every rule on your PC with fresh VRChat data.
- Nothing invites someone who did not ask, except people who opted in by booping you with the
  emoji you show; a boop with Stop always cancels that.
- Live location links need no account. The History Sync server only stores the location
  encrypted with a key in the link, and invite-only instances are never published. They are
  the only feature that contacts the History Sync server without pairing, and only while a
  link is on.
- Fixed limits keep the automation at the pace of a person.
- Rules, parties, opt-ins and live links stay on the PC; Settings Sync never copies them.

### Shared world collections on the fork's own service

A world favorite group can be shared as a public page on the RemoteSync website and updated by
sharing it again; manage shares on the website.

- Needs a paired RemoteSync account.
- Sends only what the page shows.
- Nothing goes to upstream's `vrcx-0.dev` services.

### Year in review for any year

Upstream VRCX-0 makes the Activity page's Year in review only for years listed in the app
(2026 so far), and keeps the recap it builds for a year until you regenerate it. The fork can make one for
any year your game log has activity in: the Year in review button lists those years and
builds the chosen one when you pick it. A finished year's recap is kept; the current
year's is rebuilt once a day. The ready notice runs from December 1 through January.

### Year in review music from this fork's releases

Upstream VRCX-0 downloads background music for the Activity page's Year in review from its
`vrcx-0.dev` server and keeps it in a cache folder. The fork plays its own CC0 tracks
instead (listed with their sources in `data/recap-music/README.md`), downloaded from the
`data-assets` release on GitHub only while the recap is open. The track list is signed with
the update key and every file is checked against it; nothing is written to disk, the music
is dropped when the recap closes, and the app names each piece while it plays. On Linux the
recap has no music and nothing is downloaded, because playing audio in the Linux webview can
crash the app.

### Self-hosted Recorder (experimental), from this fork's builds

Upstream's recorder is kept: a small server program you run on an always-on Linux machine or Windows PC that
logs in to VRChat with your account while the app is closed, so friend activity from that time
is filled into the Feed when you come back. Set it up under Settings > Sync Options.

**History sync (RemoteSync) is preferred over the recorder.** The recorder is upstream's system
and is kept only so it keeps working for people who rely on it. If you are choosing between
the two, choose History sync.

- **Nothing is sent until you set it up.** Nothing is sent until you enter a recorder address
  and password, and login details only go to your own recorder.
- **Built by this fork.** The install script, Docker image
  (`ghcr.io/nanashithenameless/vrcx-0-logger`) and binaries come from this repository's nightly
  builds. There is no beta channel, and the app accepts any recorder that speaks a compatible
  protocol instead of matching stable and beta releases.
- **One or the other with history sync.** Connecting a recorder is refused while history sync
  is on, and turning history sync on is refused while a recorder is connected. The recorder's
  address and password are never included in settings sync.
- **Keep it on your own network.** Traffic to the recorder is encrypted with the recorder
  password but uses plain HTTP unless you give an `https://` address, so keep it on your own
  network or a VPN.

See the [recorder guide](RECORDER.md).

### Import from VRCX or VRCX-0

Merges the other app's database and adds settings you have not set here yet. **Merge a database
file** (Settings > Advanced > Import & recovery) does the same for any VRCX, VRCX-0 or
VRCX-0-Nanashi database file you choose, such as an old backup, like VRCX's DB Merger. Settings
are not read from the file, and a file that is not one of these databases is refused.

### VRCX features upstream VRCX-0 does not have

- **VRCX IPC** (Settings > Integrations), off by default: programs made for VRCX can add custom
  user tags, Game Log entries and launch commands over VRCX's pipe. The pipe name and, on Linux
  and macOS, the socket path can be changed. See [INTEGRATIONS.md](INTEGRATIONS.md#vrcx-ipc).
- **Persistent World Info** (Settings > Integrations), off by default: worlds made for VRCX can
  save values through VRChat's log and read them back from `127.0.0.1` (port 22500 by default,
  changeable). VRCX itself dropped this. What worlds saved in VRCX can be imported from VRCX's
  `VRCX-WorldData.db`. See
  [INTEGRATIONS.md](INTEGRATIONS.md#persistent-world-info).
- **Send Announcement**: in a group instance you are in, with the group's permission to post
  instance announcements, the megaphone button next to the instance shows a message (and
  optionally an image) to everyone there.
- **VRChat Announcements** (Tools > Other): VRChat's help articles and in-game banners.
- **Find codes** (Tools > Inventory): searches for VRChat redeem codes with the search engines
  you choose in Settings > Integrations > Code Search (none by default), in your browser or
  inside the app, and the AI Assistant can search the web for them when **Allow web search** is
  on. **Redeem** takes several codes at once, redeemed one at a time with a pause between.
- **Free store items** (Settings > Notifications > In-App Indicators), off by default: checks
  the VRChat store every 3 hours, notifies you through your notification channels, and offers
  to claim free items you do not own yet. **Check now** looks right away. Nothing is claimed
  until you choose **Claim All**.

## AI Assistant and reminders

### The AI Assistant is off by default

Formerly called Social AI. Turn it on under Settings > AI. Nothing is sent to an AI service
while it is disabled. The chat has its own **AI Assistant** entry in the main left navigation
(layouts that had it in the default Social folder are moved once).

### Help with the app and its settings

The assistant can read every doc in this repository's `docs/` folder, plus the README, which
ship inside the app. Ask how a page or feature works and it answers from them; reading them
sends nothing anywhere except to the AI service you connected.

The assistant can find settings by what they do, explain them, and show you where they are:
it closes the chat, opens Settings at the setting, keeps it highlighted, and leaves a small
guide card with a button back to the conversation.

It can also offer to change a supported setting for you. A themed **Permission required**
card appears in the chat with the setting, its current and requested values, location, and
what the change does. Choose **Allow**, **Deny**, or **Show me the setting**; nothing changes
before Allow. Like upstream, other changes (favorites, friend notes, the VRChat Chatbox) ask
for approval. The fork also gates reminders and settings, uses Approve and Decline for
actions, and asks again for every change; there is no approve-all.

An explicit per-setting allowlist includes ordinary appearance and notification options,
startup, updates, login delay, the existing proxy toggle, Discord and integration toggles,
webhook options, history recording, per-field Profile History recording and sync, sync
interval and pause, Settings Sync, URL warnings, and Anonymous adoption count. Values and
save actions match Settings. Permissions, credentials, connections and pairing, destructive
maintenance, and automatic blocking, hiding, banning or friend-request rejection stay
manual. Device opt-outs for adoption count still apply. See [AI Assistant](AI_ASSISTANT.md)
for the supported categories and restrictions. To stop all edit requests, turn on **Don't
let the AI ask to make changes** in the chat settings, or as the default under Settings > AI.

Supported APIs:

- OpenAI-compatible (Chat Completions and Responses)
- Azure OpenAI
- Anthropic
- Google Gemini
- Vertex AI
- Ollama
- Cohere
- Amazon Bedrock
- Local or LAN models with no key, and custom headers

### Assistant reminders

Ask the assistant (and approve its request) to tell you when a friend comes online, goes offline,
moves, joins you or leaves your instance, or at a time.

Reminders are saved, fire as normal notifications with the chat closed, and have their own
**Reminders** entry in the left navigation (and a card under Settings > AI).

## Safety

### Safety watchlists and warnings

Settings > Advanced > Safety watchlists and warnings holds group/avatar watchlists, opt-in
community lists, and URL-host warnings.

**Watching and warnings**

- Group/avatar profiles have a Watch button; user/avatar profiles show community-list matches.
- Warning delivery uses the System & Safety filters and custom sounds.
- Logged URLs are inspected locally without fetching or resolving them.
- Game-log tables and sessions show inline warnings without opening logged URLs.
- Players already in the instance when the app starts or a list updates are warned about too,
  never acted on.

**Community lists**

- Community sources default to warnings.
- Automatic user blocks and bans from selected owned groups require explicit configuration and
  are recorded in Safety history.
- Community lists hosted on GitHub are mirrored locally and refreshed when the repository
  changes.

**What is checked**

- Group checks cover public memberships.
- Your own avatar ID can be confirmed through the API; other players' avatar alerts use names
  and explicitly mark the ID as unverified.

**Blocking avatars**

- Avatar lists offer reviewed batches of up to 25 exact IDs to block, with cancellation and
  per-ID results.
- A name match alone never blocks: an on-demand instance check looks names up with your avatar
  search provider and offers a confirmed block only when exactly one listed ID matches.
- Avatar lists can also be hidden account-wide at a throttled pace (daily cap, backoff).
  Turning that off never unblocks, and unblocking is a separate reviewed action. Its progress
  has its own history so it never pushes alerts out of Safety history.

Instance kicks remain unavailable.

## VR overlay

### Wrist overlay pages

The wrist menu shows the feed, the players in your instance, and the players you have notes on.

- **Pages.** Under Settings > VR you choose which pages appear, their order, whether the newest
  feed entry is on top or on the bottom, and the player order.
- **Friends in yellow.** Friends' names are yellow in the feed too; favorites also get a star.
- **Timeout.** The menu closes after 15 seconds without interaction by default; set the menu
  timeout anywhere from 5 to 255 seconds.
- **Switching pages.** Pressing the menu button while the menu is already open switches to the
  next page and restarts that timer - you never have to close and reopen it. A second press
  within 1 second of opening the menu (a double press) only keeps it open; press again to
  switch. Set this double press cooldown from 0 (off) to 5000 ms.
- **One menu at a time.** With the menu on both hands, opening it on one wrist closes it on the
  other. Each time the menu opens, on either wrist, it starts on your first page.
- **Full instances.** The Players and Notes pages list everyone in the instance with all of
  their details; when a full instance does not fit, they add columns and then use smaller text
  instead of leaving anyone out.
- **Player details.** Every player shows their state, platform, an 18+ badge when VRChat
  reports one, the profile languages you both list (such as `ENG, JPN`), and status text.
  While these pages are open the app loads each player's VRChat profile once every 10 minutes,
  one request at a time, reusing profiles the Player List page already loaded. You are listed
  last, with your own details and all of your languages. Friends' names are yellow.
- **User badges.** Built-in, global and custom user badges show after names on the Feed,
  Players and Notes pages, and on HMD notification cards and the Desktop Overlay.

### Live subtitles

On Windows, Settings > VR > Live Subtitles writes down what is said in VRChat and shows it in the
headset and on a **Subtitles** page of the wrist menu. It is off by default. Speech is recognized
on your PC with a model the app downloads after you confirm, by your own Ollama, or by a server
or online service you choose. Lines can be numbered by voice, without ever naming who is speaking.
Subtitles can also be translated, and saved on this PC for as long as you choose, with rules for
users, friends, watched users and groups, worlds and instance types. Sound is never saved. See
[Live Subtitles](NOTIFICATIONS_AND_VR.md#live-subtitles).

### Wrist menu size and placement

Under Settings > VR you can:

- Set the menu's width and maximum height in centimeters (it is shorter when there is less to
  show).
- Set the text size of the header, footer and content separately.
- Move it sideways, up or down and out from the wrist, and tilt it.
- Choose which edge stays fixed as it grows (bottom by default, so it grows upward).

### HMD notifications fit their text

Short notifications get small cards, long ones wrap onto more lines instead of being cut off,
and the text size is adjustable under Settings > VR. Friends' names are yellow, and favorites
also get a star.

### Movable HMD notifications

On top of the Top, Center and Bottom positions, two sliders under Settings > VR move HMD
notifications left or right and up or down by up to 50 cm. Turn on Overlay Test there to see
the result while wearing the headset.

## Notifications and media

### VRCOSC is recommended for Chatbox

Tools > Chatbox recommends [VRCOSC](https://github.com/VolcanicArts/VRCOSC) for a more
capable chatbox, with a **Get VRCOSC** button that opens its GitHub page.

### Custom notification sounds

Under Settings > Notifications, choose a built-in sound or an audio file and volume per event
for anyone, friends, or favorite friends.

- Sounds work in background mode and respect Do Not Disturb and privacy lock.
- **Test sound** plays your own file only after you pick it with **Browse** since the app started (or
  when it is inside the app or VRChat data folders); notifications themselves play it as usual.
- Built-in sounds are CC0 clips listed in
  [crates/host-desktop/sounds](../crates/host-desktop/sounds/README.md).

### Instance Rules can match all or any condition

Tools > Instance Rules can require VR or desktop mode and specific worlds, and combine
conditions with **All** or **Any**. See [TOOLS.md](TOOLS.md#social-automation).

### Keeps the PC awake

Optional, on by default, so live updates keep arriving while the app sits in the tray; the
screen can still turn off.

## Interface

Favorite Avatars loads up to 1,000 recently worn avatars in Local History.

| Change                                    | Details                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| ----------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Profile decorations are hidden by default | VRChat profile backgrounds, avatar frames, profile and nameplate effects stay off in the user dialog, friends sidebar, user hover cards, Friends Locations and the Activity journey until turned on under Settings > Interface > Profile Appearance.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| One date format everywhere                | Dates show as `hh:mm:ss AM MM/DD/YY` by default. Under Settings > Interface > Time/Date, pick time-first or date-first with MM/DD/YY, DD/MM/YY or YYYY-MM-DD, or the language default. Today's feed entries show only the time.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| Per-PC timezone                           | Settings > Interface > Time/Date accepts an IANA timezone such as `America/Chicago` or a fixed offset such as `UTC+05:30`. Blank follows the system timezone. The setting applies to displayed dates, reminders, calendar filters and Rust overlays, and is never synced to another PC.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| Resizable feed columns                    | In the feed's column view, drag a column's right edge (or focus it and use the arrow keys) to set its width.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| Local fonts by default                    | Bundled 0xProto and system CJK fonts work offline. Additional online font choices are labeled in Settings > Interface.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| Custom user badges                        | Settings > Social > User Badges adds your own badges next to user names (lists, feed, game log, sidebar, hover cards, user dialog, notifications, and as icon tiles on the VR wrist menu, HMD notification cards and Desktop Overlay). A badge has a name, color and any [Lucide or Lucide Lab](https://lucide.dev/icons/?library=lab) icon (code, shield and award-style icons are kept for the built-in and global badges), and applies to listed users, all friends, a favorite friend group, members of a VRChat group or one of its roles (each user's own group list is trusted when seen; a fetched member list fills in the rest), a trust rank, VRC+ supporters, users with visible VRChat age verification (any, or 18+ only) or explicitly verified users whose verification is hidden, users on a given platform (PC, Android, iOS), online users with a given status, users whose memo or note contains some text, or users whose VRChat bio or pronouns contain some text. A user can carry several badges. The user dialog's action menu has a Badges submenu to tick a user onto existing badges or create a new one for them. Badges are saved with your settings and are visible only to you. Three badges are built in and always shown: the fork developer, the upstream developer, and VRChat Staff (any account VRChat marks as staff, or a member of VRChat's official team group VRCHAT.0000, learned from the user's own group list when the app loads it). Global badges (below) come next. Custom badges can be added on top of them, but their icons cannot be reused. |
| Global badges                             | Badges the developer gives to people who helped the fork: Sponsor, Donator, Early Supporter, Contributor, Security Reporter, Code Reviewer, Bug Hunter, Tool Maker, Theme Artist, Docs Writer, Accessibility Reviewer, Beta Tester, Promoter, Idea Contributor and Special Thanks, plus one-off badges for something specific. Every user of the fork sees them, always shown and never collapsed, with a tooltip saying why and since when. Each has its own colors, any [Lucide or Lucide Lab](https://lucide.dev/icons/?library=lab) icon, and one or more effects that can be combined, such as shimmer, flow, sparkle, embers or flip (list badges animate only on hover, and none do with reduced motion). The developer can preview every badge and effect in the badge editor's Gallery view. The list is `data/global-badges.jsonc` in this repository: every release has it built in, and the app checks every 6 hours, and whenever you check for updates, for a newer copy published under the `data-assets` release, signed with the same key as app updates (an unsigned or older copy is ignored). That check is a plain download from GitHub with no login and nothing about you. Badges are given by hand and only with consent, because the list is public: to ask for one, open a [badge request](https://github.com/NanashiTheNameless/VRCX-0-Nanashi/issues/new?template=badge_request.yml). Nothing is for sale.                                                                                                                                                             |
| English only                              | Other UI translations were removed. Support (issues, questions) is offered in English only; other languages, including any custom translations you load, are not officially supported on this fork.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |

The **Docs** page in the left navigation shows all of the project's documentation inside the
app: this page, the user guide, install and build notes, telemetry, the recorder guide and
more. It has search and a contents list, follows links between docs, opens other repository
files on GitHub, and loads no images or anything else from the web.

Custom badge rules are set up as a sentence: "Show this badge for users who match
ALL / ANY / NONE of these", with each condition reading as plain words (are your
friends, were last on PC, have the status Join Me). Conditions can be grouped
("who match ANY of these") and nested, reversed with Not, or switched off with Use
without deleting them. A combine choice only appears once two or more conditions
in a list are on; a single condition decides by itself, and a list with none on
never matches. The editor shows the whole expression in plain words and as a
condition map leading to the badge. A Self condition matches whichever VRChat
account is signed in. Turning on advanced logic adds XOR, NAND, XNOR (also called
XAND) and an interactive logic guide with diagrams and a truth table. Existing
badges keep OR matching. Missing profile information counts as no match before Not
is applied. Manual assignments from the user dialog always add a user with OR while
preserving the badge's other rules.

Badges can be exported and imported as JSONC (JSON with comments), one at a time or
the whole list, by copying the text or saving and opening a `.jsonc` file. Import
accepts a full export, a list or a single badge; badges with the same ID replace
the saved ones unless you choose to add copies. Fetched VRChat group member lists
are left out of exports.

Absolute dates are stored as signed Unix epoch seconds in UTC. Updates convert existing
ISO dates and millisecond timestamps automatically. Distinct old game-log events within
one second keep separate identities, and repeated imports still deduplicate them. Old
history and backup formats are accepted at import boundaries. Durations keep their existing
units; signed protocol envelopes retain the units required by their protocol version.
See [Dates and timezones](TIMESTAMPS.md) for migration, timezone and sync compatibility details.

## App identity, links and updates

### Separate app identity

Installs and runs side by side with upstream VRCX-0, with its own data folder
(`VRCX-0-Nanashi`).

- With no fork profile, first launch automatically imports upstream VRCX-0 or original
  VRCX, including custom data locations. Imports use verified snapshots and resume after
  interruption; source files are never changed. Existing fork profiles take priority.
  When the source uses a custom location, the app first asks where to keep its own data:
  the default folder, an automatic port of the path (its `VRCX-0` folder renamed to
  `VRCX-0-Nanashi`, offered only when there is one) or a folder the user picks.
  Settings files saved with a UTF-8 byte order mark, as original VRCX writes them, are read
  normally. A damaged original VRCX settings file (empty, zero-filled or not JSON) is skipped
  and the default `VRCX.sqlite3` is imported without it, instead of stopping startup.
- Older fork databases and settings migrate to `VRCX-0-Nanashi.sqlite3` and
  `VRCX-0-Nanashi.json`, keeping the originals for recovery. Releases before 3.0.1
  are blocked by the updater.
- Its own link scheme is `vrcx-0-nanashi://`, and `vrcx-0://` / `vrcx://` links are accepted
  too.

### Legacy VRCX links work

`vrcx://world/...`, `vrcx://avatar/...`, `vrcx://user/...`, `vrcx://group/...` and
`vrcx://addavatardb/...` open in this app. If the original VRCX or upstream VRCX-0 is also
installed, whichever app registered a scheme last handles it.

### Launch without Steam

Set the VRChat install folder in Launch Options to start VRChat directly.

### VRCX startup folders

Besides its own list, App Launcher starts the shortcuts and programs (`.exe`, `.lnk`, `.url`,
`.bat`, `.cmd`) in two folders when VRChat starts, using the VRCX layout: files in the folder
start every time, files in its `desktop` subfolder only without SteamVR, files in its `vr`
subfolder only with it. A file is skipped while it is already running and closed when VRChat
closes.

- **This app's folder.** `StartupApps` in the data folder, on by default. "Open folder" creates
  it.
- **VRCX's folder.** `%AppData%\VRCX\startup`, off by default so apps do not start twice while
  VRCX is still running. It is only read, never created or changed.

### Updates come from this fork's releases

Not upstream.

[Back to the README](../README.md)
