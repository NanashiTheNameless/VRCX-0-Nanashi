# Dialogs

Clicking a person, world, avatar, group or instance anywhere in the app opens its dialog. Each
dialog has tabs and an actions menu. What you can do depends on whether it is yours, whether
you are friends, and your permissions in VRChat.

Most dialogs can copy the ID, the VRChat link, and a **VRCX-0-Nanashi link**. A VRCX-0-Nanashi
link opens the same thing in VRCX-0-Nanashi through the RemoteSync website, and carries a
preview so it looks good when pasted; the plain VRChat link is always available too. See
[FEATURES.md](FEATURES.md) for how these links work.

## User dialog

The user dialog expands within the available window width for long content.
When its tabs overflow, use the arrow buttons, mouse wheel, trackpad, or keyboard
to reach every tab. Selecting a tab brings it into view. Long bios, notes, and
memos grow with their contents; the tab scrolls when it reaches the window limit.
Use **Refresh** on Groups, Worlds or your purchased avatars to fetch the latest list
from VRChat.

### What it shows

- The user's name, status (Online, Join Me, Ask Me, Do Not Disturb, online on another
  platform or the website, Offline), status text, pronouns, trust level and
  [badges](BADGES.md). The side rail beside the tabs lists their bio links, each with a copy
  button.
- **Current location** with the world's thumbnail, the instance, its creator, whether it is
  age-restricted or closed, and who else is there. From here you can join (Launch/Invite) or
  invite yourself; the instance actions are labeled buttons such as **Join**.
- **Info**: bio (with **Translate Bio** when translation is set up, and clickable bio links;
  right-click it and choose **Copy** to copy the selected text, or the whole bio),
  languages, the group they represent, avatar info, home world, VRChat note and your **local
  note**, previous display names, status history, last seen, join count, **time together**
  (how long you have played together), play time, when they joined VRChat, when you became
  friends (and friendship history if you unfriended and re-friended), whether they allow
  avatar cloning and boops, and VRChat Credits.
  For other users, last seen, join count and time together keep their rows even without
  recorded encounters, showing `-` for missing values. Join count opens instance history
  only when a count is available.
- **Groups**: their groups, with owned and mutual groups first; sort alphabetically, by
  members or in their in-game order. Member totals use a person icon and a number; long
  lists scroll inside the tab. Only your own profile shows the owned-group limit.
- **Profile History**: observed changes to status, status text, bio, pronouns, display name,
  bio links, profile pictures, profile decorations, badges, tags, age verification and
  avatar cloning, with before and after values, field filters and older entries. Also available on your own profile.
  Recording is opt-in for each field; see [Profile History](PROFILE_HISTORY.md).
- **Worlds** they made, sortable by name, update, creation, favorites or popularity, and their
  public **Favorite Worlds**.
- **Avatars** they uploaded that are public (all of yours, including purchased, on your own
  profile). When Remote Avatar Database is enabled, other users' avatar counts query the
  selected external provider using the viewed author's public VRChat ID. These requests
  send no install or tracking ID.
- **Mutual Friends**, sortable by last active or your friend order. Friends who hide the
  connection show as undisclosed. Switch from **Friends** to **Mutual Friend Graph** to see how
  those friends know each other, with each friend's profile picture on their dot. The viewed
  profile is omitted from this graph, and labels move or hide to avoid overlapping.
- **Activity**: a calendar of when they were online (the "green squares", which you can't
  farm), their most active day and peak hours, your **online overlap** with them, and their
  most visited worlds (by time or visits, optionally without their home world). Pick 7, 30, 90, 180 or 365 days, or all time.
- **JSON**: the raw data, for the curious.

The user's friend status and friends in their current instance update live. Other friends'
details use a snapshot taken when you open or refresh the dialog.

Tabs show a dimmed zero when a count is known to be empty; an unknown count stays blank.
Instance History and Feed opened from Info have an **Info** back button.

Tabs keep their contents after the first visit while the dialog stays open, so switching
back preserves their controls and scroll position. Hidden tabs catch up when you return.

### Actions

- **Invite**, **Request Invite**, **Send Boop**, **Invite to Group**.
- Friend requests: send, cancel, accept or decline. **Unfriend**.
- **Edit Note and Local Note**. The VRChat note is stored by VRChat; the local note only in
  the app. The app keeps a local copy of your VRChat notes for searching and refreshes it
  when you sign in and every hour, so notes you add, change or clear elsewhere are picked up.
- **Show Instance History** with this user.
- **Favorites**: add friends or non-friends to local user groups. VRChat friend favorites
  remain limited to friends. A favorite star shows the groups the person belongs to.
- **Show Avatar Author** and fallback avatar details for the avatar they wear.
- **Moderation**: block, mute, hide or show their avatar, reset avatar visibility, enable or
  disable avatar interaction, mute the chatbox, and **Report User**.
- **Group Moderation**: kick or ban them from groups you manage.
- **Badges**: tick them onto your custom badges or make a new badge for them. See
  [BADGES.md](BADGES.md).
- On your own profile: **Edit Profile** (bio, links, pronouns, languages), **Edit Social
  Status** with saved presets, **VRChat Account**, and your profile media (banner and
  icon, managed in the Gallery). For a solid banner color, use the color picker or enter
  a 3- or 6-digit hex color, with or without `#`, then choose **Apply Color**. The preview
  updates for valid colors; invalid values cannot be applied.
  **VRChat Account** has two tabs. **Content Filters** switches VRChat's filters that hide
  avatars and worlds tagged with excessive gore, extreme horror, intense violence, sexually
  suggestive content, or adult language and themes; changes save to your VRChat account and
  apply in game. **Account Standing** shows your standing as VRChat reports it. Each active
  issue lists its restriction, the reason, when it expires and how many days are left until
  it is removed from your standing. The raw data is available below.
  The header of your own profile also has switches for avatar cloning, booping, showing
  mutual friends and Discord connections, and, on an age-verified account, **Show Age
  Verification** (shows or hides your 18+ badge to others).
- Copy the user ID, VRChat URL, display name, or open **Show Discord Connections** and
  **Show Mutual Friends**.

While [live subtitles](NOTIFICATIONS_AND_VR.md#live-subtitles) are saved, the `...` menus of the
user, world and group dialogs have a **Subtitle rule** item that sets how long their lines are kept.
It reads **Edit subtitle rule** when a rule exists. Your own user dialog does not have it.

Group and avatar headers have a **Watch** button (eye icon) that adds them to your safety
watchlist. It changes to **Stop watching** (crossed-out eye) while they are watched.

The developer's own user dialog always uses a black, white and red color scheme.

## World dialog

### What it shows

- The side rail shows the world's players online now, favorites, visits, capacity and when
  you last visited, its rating score, and its ID and links with copy buttons. Badges under
  the name show its release status and its restrictions in plain words (emoji, stickers,
  pedestals, prints, drones or items disabled, third-person view disabled, debugging
  allowed).
- **Info**: name, description (with **Translate Description**), then sections: **You and
  This World** (your local note, **your last visit**, **your visits**, **your time spent**,
  friends who visited and when they last did), **Audience** (players now, split into public
  and private, favorites and favorite rate, visits, capacity, heat and popularity),
  **Release** (when it was created, updated and published, and published to Labs, release
  status), **Technical** (version, platforms, allowed video player domains, persistent data
  and its cache size on your PC, YouTube preview) and **Tags & Restrictions** (author tags,
  restrictions and other attributes, plus the world's **AI tags** and **AI disclosure** when
  the creator set them).
- **Instances**: the world's open instances with their players and friends in them. Each row
  leads with the room name when the instance has one, followed by its location, category and
  vibes, its description, and its languages on the right, keeping the languages the host set
  apart from the languages of the people in the instance now. The first language appears
  beside the instance actions, with a +count for more; hover to see them all. The generic
  Multiple Languages entry is omitted when specific languages are available. The **With friends** and
  **Hide closed or full** toggles above the list narrow it, the filter menu (shown when any
  instance has a category, vibes or languages) filters by those, and **Clear filters** resets
  it. The refresh button reloads the world and its instances. The list puts
  the instance you opened first, then the one you are in, then instances with more of your friends, then ones you can
  join (not full, and not age-gated unless you are age verified), then ones whose players
  mostly speak a language on your profile, then the busiest. Languages show by name, with
  short codes in table columns. The pin button next to it pins the world to the side panel
  to keep watching its instances.
  Instances where your friends are located also appear when absent from the world's public
  list, with player counts and instance details loaded through the same lookup.
  Public instances show their owner when the fetched instance details identify one.
  Instance descriptions that repeat the world description are hidden.
  Instance rows update when their details change; action and information tooltips appear
  when you hover over or focus their controls.
- **Screenshots** you took in this world.
- **JSON**.

### Actions

- **New Instance** (and self-invite or open in-game at once). See [New instance](#new-instance).
- **Share**, copy the links, **Make Home** or **Reset Home**.
- Favorite it, locally or in VRChat.
- **Like** or **Dislike** it from the menu; unticking your current rating clears it.
- **Show Instance History** for this world.
- **Local Data**: open the world's cache, delete it from the cache, and delete its persistent
  data.
- For your own worlds: edit details, image, content warnings, settings and tags, allowed video
  player domains, download the Unity package, publish, publish to Labs (once every 7 days),
  unpublish and delete.

## Instance visit history

User, world and group dialogs and visit-history popups share a compact list with a sticky
header. It shows the 50 most recent matching visits, with the full date and time, world or
instance, creator and duration. Search matches the displayed date and creator name as well
as the recorded details. World visits have their own creator column.

Select a row to open its instance details and player history; use Back to return to the list.
The row actions let you copy the instance ID or delete the visit after confirmation. In the
user dialog, **Open full instance history** opens the complete history page; its dialog search
only covers the 50 loaded visits.

## Avatar dialog

### What it shows

- The side rail shows its ID and links with copy buttons and a row per platform (PC,
  Android, iOS) with its performance rating and download size. Badges under the name show
  what matters about it, such as being on the Marketplace.
- **Info**: name and description, then sections: **You and This Avatar** (your local note,
  how long you have worn it), **Details** (when it was created and updated, version,
  visibility, store listings, its gallery and attributes), **Performance** and **Tags**.
- **Performance**: the full performance stats against each platform's limits.
- **JSON**.

### Actions

- **Select Avatar** to wear it, or **Select Fallback Avatar**.
- **Block Avatar** or unblock it.
- Favorite it, locally or in VRChat.
- **Open Cache** or delete it from the cache.
- For your own avatars: make public or private, edit details, content tags and image, manage
  tags, download the Unity package, create, regenerate or delete its impostor, and delete it.

## Group dialog

### What it shows

- The header names the owner. The side rail shows its member count, join state, privacy,
  your membership, URL and ID.
- **Overview** shows only what the group has: a link to its open instances, the
  announcement, rules, recent and upcoming events, and basics (creation date, your last
  visit, roles and tags). Right-click the group's description and choose **Copy** to copy the
  selected text, or all of it.
- **Instances**: the group's open instances, with their count on the tab and a **Hide
  closed or full** toggle.
- **Events**, **Posts** and **Photos**.
- **JSON**.

Visited group tabs keep their contents while the dialog stays open. Hidden tabs catch up
when you return, and switching to another group clears the set of retained tabs.

### Actions

- **Join Group** (or cancel your join request), **Leave Group**, **Block Group**.
- **Represent Group** or stop representing it, and set its **visibility** on your profile
  (everyone, friends or hidden).
- **Subscribe** or **unsubscribe** from its announcements.
- **Invite to Group**, **Share**, save it to [Saved Groups](PAGES.md#favorites).
- With permissions: create posts and events, manage or view roles, use the moderation tools
  (members, bans, invites and join requests), edit the group's details, banner and icon, and
  delete it.

The moderation audit log can filter by event type, date range in your selected display
timezone, target user and moderator. Right-click a member in the moderation tables and choose
**View group history** to open that user's audit entries, or **Report User** to report them
to VRChat; right-click an audit entry and choose **Only show actions by** to filter by its
moderator. Clear the user or moderator filter to return to the full log.
How many links, languages and roles a group can have comes from VRChat's current limits.

## New instance

Choose the **access type** from a row of buttons (Public, Friends+, Friends, Invite+, Invite,
or Group with Group Members, Group+ or Group Public), the **region** (US West, US East, Europe,
Japan), a minimum avatar performance, queue and age gate, and an instance name. Then **Create
Instance** or **Create and Invite**. The normal form leads with access and name, then a
collapsed **Instance Details** section, then the region and other options. While collapsed,
Instance Details shows a one-line summary of the chosen category, languages, vibes and
description, or "Not set".

Inside Instance Details you can add a description (up to 256 characters), up to three
languages, a category, and up to three vibes. Categories are chips, and the first one is selected by default; hovering one
shows its translation when VRChat provides one. Categories and vibes come from VRChat's current options; the first selected
vibe is the main one. Instance names allow up to 128 characters, and long saved names wrap
in the preset picker. These choices are remembered for the next instance. **Reset to Defaults**
restores the normal form's defaults without deleting saved instance-name presets.

For Group instances, the group list offers only groups where your permissions let you create
an instance, and group access types you cannot create are disabled. Group Public is also
disabled for private groups. If your permissions cannot be loaded, every group is listed.

## Launch

The launch dialog opens an instance: in VR, in desktop mode, or in your running game, or send
yourself an invite. **Switch avatar before joining** changes your avatar first, from your
current, own or favorite avatars. You can copy the VRChat link, the VRCX-0-Nanashi link or the
instance ID, or share it.

Expand **Launch profile** to enter a VRChat profile number. Each profile keeps its own login;
the dialog remembers, separately for each of your accounts, whether the section is open and
the five most recently used numbers. This selection replaces any
`--profile` in Launch Options. Keep `--profile` out of Steam's launch options, since the app
cannot inspect them. Starting a profile that is already running is refused; if running
profiles cannot be identified, the app asks before starting another client. The avatar
switch runs after that check.

Instance owners can rename their own instances without VRC+. Group instance renaming still
requires the group's permission.

## Send Announcement

In a group instance you are in, if your group role may post instance announcements, a megaphone
button appears next to the instance. It sends a message to everyone in the instance, with an
image from your VRChat gallery or, without one, the group's banner.

## Instance History

Opened from a user or world, it lists the instances you shared, with a **Players** table and a
**Timeline** chart of who was there when. You can copy the instance ID or world name.
