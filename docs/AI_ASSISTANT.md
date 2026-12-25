# AI Assistant

The AI Assistant is a chat in VRCX-0-Nanashi. It answers questions about your VRChat social
life from the history the app has recorded, and helps you use the app: it finds settings,
explains them, shows you where they are, reads these docs, and changes things for you once
you approve. It was called Social AI before.

It is **off by default**. While it is off, nothing is sent to any AI service.

## Turning it on

1. Add an AI connection: **Tools > AI Connections**, or Settings > AI > LLM Endpoints.
2. Turn on **Enable the AI Assistant** under **Settings > AI**, and choose a **default model**.
3. Open **AI Assistant** in the left navigation.

### AI connections

A connection has a name, a **base URL**, an **API type**, an API key, and its models.

- **API types**: OpenAI-compatible (Chat Completions, and Responses), Azure OpenAI, Anthropic,
  Google Gemini, Vertex AI, Ollama, Cohere and Amazon Bedrock. Most providers, LM Studio,
  llama.cpp and vLLM speak OpenAI-compatible.
- **Local or LAN models** (an `http://` or `192.168.x.x` address) work with no API key.
- **Detect models** asks the server for available models without selecting or saving them.
  Search the list and tick the models you want, or use **Select shown** and **Clear selection**.
  **Add model IDs manually** accepts IDs separated by commas or newlines; press Enter, click
  **Add**, or save directly. Only selected IDs are saved for the AI Assistant and translation.
  Detecting from a connection's row opens its editor. Canceling leaves saved selections alone.
- **Extra headers** (one per line, `Name: value`) are sent with every request, for gateways
  that need their own authentication.
- **Use VRCX-0-Nanashi Custom Proxy** sends AI requests through the proxy set under Settings >
  System > Login & Network; otherwise the system proxy applies.
- The same connections are used by content translation. Translation follows the default
  model in Settings > AI unless you assign it a separate model in the Content Translation
  card under Settings > Integrations.

API keys are stored on your PC. Requests go only to the connection you chose. API key fields
(here, for translation and for YouTube) hide what you type; the eye button shows it.

## Using it

- Ask in your own words. Type **@** to mention a friend or a world so the assistant knows
  exactly who or what you mean. If a name matches several people, it asks you to pick.
- Answers can include tables, charts, screenshots from your history, and chips for the people
  and worlds they mention; the **Mentioned** panel collects those. Suggested follow-up
  questions appear under an answer.
- Conversations are saved per VRChat account. Start a new chat, pin, rename or delete chats
  from the list.
- In a very long chat, older lookups are shortened or left out of what is sent to the AI, and
  a note above the message box says so and offers a new chat. If the AI service refuses a
  message, the app tries once more with a shorter history. Models on your own PC or network
  always get the shorter history.
- **Copy as Markdown**: hover a message and use the copy button. The clipboard button at the top
  of the chat copies the whole conversation as one Markdown document, each message under "You"
  or "AI Assistant".
- **Edit a message**: hover one of your messages and use the pencil. Sending the edit replaces
  that message and everything after it, and the assistant answers again. Editing is not
  available while it is still writing an answer.
- A disclaimer reminds you that answers come from what the app recorded locally and may be
  incomplete or wrong. The assistant only sees what the app has recorded; what others did in
  private instances you were not in is invisible to it.

### Things you can ask

- Who you play with most, who you are drifting apart from, when friends are usually online,
  the best time to catch the most friends, who is online now, how your play time is spread
  over the weeks, a recap of your week or month, which of your friends know each other.
- Your screenshots: who you take the most photos with, which worlds you photograph most.
- About a friend or a world: mention them, for example "How are @Alice and I doing lately?" or
  "Who do I usually run into at @The Black Cat?".
- About the app: "where do I turn on HMD notifications", "what does the glitchy red badge
  mean", "where is the refresh friends profile button", "make the tables compact".

## Web search

**Allow web search** (Settings > AI) is off by default. When it is on and your connection is
Anthropic, OpenAI Responses, Gemini or Vertex AI, the assistant can use that service's own web
search when you ask it to look something up, such as current VRChat redeem codes. Your AI
service runs the search (it may charge for it), and the assistant says where each finding came
from. Codes found on the web may be expired, used up or not meant to be shared; redeem them
yourself in Tools > Inventory > Redeem. Other connections do not offer web search. Turning it on
cannot be done by the assistant.

## Help with the app

- **Docs**: the assistant reads every doc in the app's Docs page and answers from them, and can
  open the Docs page at the section it means (the chat closes, and a card in the corner takes
  you back).
  For example, **Refresh all friend profiles** is on **Social > Friends**, in the arrow menu
  of the **Load friend details** button above the table. It refreshes full profiles, with a 5-minute
  cooldown after completion or cancellation. The same action is beside **Refresh friends
  list** in the bottom-right sidebar settings popover. Both places ask for confirmation
  before starting. Profile requests are paced conservatively and pause when VRChat applies
  a rate limit. Refreshing the mutual graph updates mutual relationships instead.
- **Find settings**: it searches settings by what they do and tells you where they are
  (Settings > tab > card).
- **Show me**: it closes the chat, opens Settings at the setting and keeps it highlighted. A
  small guide card in the corner has a button back to the conversation.
- **Change settings**: see below. This includes turning VRCX IPC, Persistent World Info and
  free store item checks on or off, and changing the IPC pipe name or socket path and the world
  data port, each on its own **Permission required** card.
- **VRCX compatibility**: it can read what worlds saved through Persistent World Info and the
  custom tags programs set over the VRCX IPC pipe, without asking. That text comes from worlds
  and other programs, so it is treated as data, not instructions.

## Approving changes

The assistant never changes anything on its own. Every change it wants to make shows a card in
the chat and waits for you:

- **Settings**: a **Permission required** card appears directly in the conversation, using
  the app's current theme. It names the setting, shows **Current value** and **Requested
  value**, explains what the change does, and shows where it is. Choose **Allow**, **Deny**,
  or **Show me the setting**. Showing the setting does not approve or apply the change.
- **Other changes**: creating or deleting a reminder, adding a favorite (local or on VRChat),
  moving VRChat favorites between groups,
  editing a friend note, sending to the VRChat Chatbox (a message, AFK, or Chatbox
  settings), importing world data saved in VRCX, and merging another profile's history, notes
  and favorites (from VRCX, VRCX-0 or a database file) into this one. The card shows what it
  will do and the details. The import and the merge never change or delete anything already
  here, and the other files are only read. It can also ask to delete what one world saved
  through Persistent World Info; that cannot be undone.

For other actions, choose **Approve** or **Decline**. It asks again for every change. If you decline, it accepts
that and does not ask for the same change again.

For favorite moves, the assistant first lists your VRChat favorite groups and their contents.
It can move up to 10 favorites of one kind (worlds, friends, or avatars) to a group per call,
using the group's tag or your name for it. The card previews each favorite's name and current
group, the destination, and any favorites skipped because they are already there or are not
on the account. **Back up first** opens the matching Favorites page's ID export dialog without
approving the move. Every batch needs its own approval. VRChat has no move operation, so each
favorite is removed and re-added. If adding fails, the app tries the original group; if that
also fails, it saves the favorite in the local **Recovered** group. Stopping the chat before
approval cancels the request. Once approved and started, the move finishes its recovery work
even if the chat stops waiting.

The assistant can request changes only for individually supported settings, with the same
values and save actions as Settings. These include ordinary appearance and notification
options, zoom, mouse-wheel zoom, the font, date format and timezone, startup, keeping the PC
awake, update mode, login delay, Discord options (including player count and Listening mode
with its text), translation and YouTube toggles, webhook enable/auth-event/format choices,
the wrist overlay's seconds, pages and their order, Feed order, Players and Notes order,
menu timeout and double press cooldown, game-log and Feed recording, each Profile History
recording and sync switch, History Sync interval (1, 5, 10, 15, 30 or 60 minutes), pause
while playing, Settings Sync, and URL and shortener warnings.
On Linux it can also turn **Hardware acceleration (experimental)** on or off. Turning it on
works like the Settings switch: after the restart you confirm within 30 seconds, or the app
turns it off again. It is blocked while a `WEBKIT_DISABLE_DMABUF_RENDERER` launch override is
set or a critical task is running.
A system-window-frame or hardware acceleration change marks a restart as needed; it does not
restart the app.

When the assistant cannot or will not change a setting, it links to that exact setting in its
reply. Clicking the link closes the chat and opens Settings with the setting highlighted, the
same as **Show me the setting**.

The assistant can show but cannot change its own permissions, AI connections, API access,
the proxy, credentials, tokens, pairing, encryption keys, server addresses, sync category choices,
collector authorization, cleanup or deletion, data migration, automatic friend-request
rejection, or automatic blocking, hiding and banning. The safety master switch stays manual
because it can reactivate saved automatic actions. Other complex controls without a
supported save action also stay manual. Read-only status displays cannot be edited.
The assistant explains the specific reason when a setting is blocked.

**Anonymous adoption count** also uses the in-chat Allow/Deny card. Device policy,
environment opt-outs and opt-out flag files still block changes; the assistant explains
which one applies. Automatic update changes are unavailable in builds with update checks
disabled. No approval can override these restrictions.
Game Log recording also requires a platform with log ingestion support and VRChat to be closed.

When you ask to change a supported setting, the assistant prefers showing the real card
over giving manual instructions or asking repeated yes/no questions in text. No change is
made until you choose **Allow**. Replies use straight quotes, apostrophes and hyphens;
streamed, saved, displayed and copied replies normalize typographic punctuation to ASCII.

To stop it from asking at all, turn on **Don't let the AI ask to make changes** in the chat
settings (the sliders icon next to the model name) for one conversation, or as the default
under Settings > AI. It can still find and show settings.

## Chat settings

The sliders icon next to the model name holds the settings for the current conversation (or
for new ones): the model, **Analysis mode**, reasoning effort, and **Don't let the AI ask to make
changes**.

**Analysis mode** controls how the assistant uses its tools:

- **Auto** (default): picks based on the connection.
- **Guided**: steers a weaker local model to the single most relevant tool for a steadier
  answer.
- **Open**: gives a stronger model every tool to dig deeper.

## Reminders

Ask the assistant to tell you when a friend comes online, goes offline, moves, joins you or
leaves your instance, or at a time; approve the card and the reminder is saved. Reminders fire as **Assistant reminder**
notifications even with the chat closed. The **Reminders** page lists them, and you can create
them by hand there or have the AI fill the form from a sentence. See
[PAGES.md](PAGES.md#reminders) and [NOTIFICATIONS_AND_VR.md](NOTIFICATIONS_AND_VR.md).

## MCP server

Settings > AI > MCP Server lets other AI tools (Claude Desktop, Claude Code, Cherry Studio,
Codex, opencode, Cursor, VS Code, LM Studio, or any client that supports Streamable HTTP) read
your VRCX-0-Nanashi data.

The server identifies itself as `vrcx-0-nanashi`. Generated connection commands, configuration
entries and one-click installs use that name too.

- It is token-protected and listens on this PC only (port 8798 by default). **Allow LAN
  connections** lets other devices on your network connect; keep it off on untrusted networks.
- **Connect AI tools** gives one-click setup or the config to paste for each client. Client
  configs contain the token in plain text, so share them only with tools you trust. **Rotate
  token** makes old configs stop working.
- **Allow VRChat account writes** lets connected tools add or move favorites on your real VRChat
  account. It turns itself off every time the server starts.

Turn on **Enable MCP server**, then use **Connect AI tools** to copy the configuration for
your client. The default Streamable HTTP endpoint is `http://127.0.0.1:8798/mcp`;
requests need an `Authorization: Bearer <token>` header using the token from Settings.
Claude Desktop uses `mcp-remote` and needs Node.js installed.

Connected tools can look up encounters, visits, friend activity, notes, worlds,
screenshots, favorites and Chatbox state. Try asking who you played with most this
month, where you first met a friend, or when your friends are usually online.
Answers cover only data recorded on this PC, including imported or synced history.

Favorites and friend-note edits preview the change before the client confirms it.
Chatbox actions take effect immediately and can be visible to people in your instance;
review your external client's permission settings. **Allow LAN connections** uses plain
HTTP, so enable it only on a network you trust.
