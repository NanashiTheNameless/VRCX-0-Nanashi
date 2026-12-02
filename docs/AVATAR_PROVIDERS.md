# External avatar providers

Remote Avatar Database searches third-party indexes of public avatar metadata. The
providers can see your IP address, app user agent, and search text. An author
lookup sends the viewed author's public VRChat ID. The app does not create or
send a VRCX-ID or another install/tracking ID with avatar searches or counts.

Manage providers in Settings > Integrations > Remote Avatar Database, or in the
Avatar search provider dialog. VRCDB, avtrDB, VRCNDb, AviSeek, NekoSuneVR, and
VRCove are built-in providers, enabled by default. Missing built-ins are added to
existing configurations. Existing order, selected provider, custom URLs, the
Remote Avatar Database master switch, and explicit provider off switches are
preserved. Built-ins can be switched off; custom URLs can still be added.

Search queries all active providers in parallel and shows results as each one
finishes. Matching avatar IDs produce a single result: earlier providers retain
priority for conflicting values, while missing fields, nested metadata, tags,
and platform lists are combined for more complete records. Results can be paged
while other providers are still searching. A provider that takes more than 15
seconds is canceled without losing results from the others. Starting another
search or clearing it cancels pending requests and ignores late responses.

The selected provider supplies other users' avatar counts while enabled; switched-off
providers are not contacted for counts. Your own count comes from VRChat.
Third-party indexes can be incomplete or stale, so a count is the number of
matching indexed avatars returned, not a guaranteed total of all uploads.

## Additional built-in providers

| Provider                  | Native VRCX endpoint                                   | Request policy in this app                                                                 |
| ------------------------- | ------------------------------------------------------ | ------------------------------------------------------------------------------------------ |
| AviSeek by VRChat Legends | `https://aviapi.vrchatlegends.com/api/vrcx`            | At most one request per second; cache successful arrays for 60 seconds; `n=500`.           |
| NekoSuneVR                | `https://vrcavatarsearch.nekosunevr.co.uk/vrcx_search` | At most one request per second; cache successful arrays for 60 seconds; `limit=1000`.      |
| VRCove                    | `https://vrcove.st/api/vrcx/avatars`                   | At most one request every five seconds; cache successful arrays for 300 seconds; `n=1000`. |

These endpoints need no account or API key. They return JSON arrays with VRChat
avatar fields. Text searches use `search`; author searches use `authorId`.
NekoSuneVR can omit the full image URL, so its thumbnail is used as a fallback.
There are no extra client dependencies or HTML scrapers.

Requests to these three endpoints use a fresh cookie jar, the fork's contact
user agent, and no Referer, authorization, or VRCX-ID header. Request pacing,
server-directed `Retry-After` pauses, and cached responses are shared between
search and profile counts. A canceled search drops its HTTP request or queued
wait. Cancellation tokens stay inside the app and never reach a provider.
The search interface imposes a 15-second deadline per provider. Native requests
have a 45-second safety deadline and an 8 MiB response limit. Failed requests are
not cached; successful providers still contribute results if another fails.

The native endpoints return bounded result arrays without a documented search
cursor. The app paginates that returned set locally, without inventing offset
parameters or downloading the whole database. AviSeek caps text results at 500;
NekoSuneVR accepts a limit up to 1000; VRCove's author lookup has a fixed cap of
1000 and ignores `n`. A provider can return fewer results or enforce a lower cap.

## Investigation and live verification

Checked December 2, 2026, from the development machine. Direct HTTPS requests
initially used `VRCX-0-Nanashi/3.0.1` with this repository's contact link, without cookies,
authentication, VRCX-ID, or Referer. A nonempty `cat` search was checked for valid
avatar records. The three new providers were also checked with public author IDs
from their returned records; every returned record matched the requested author.
A separate live check through the app's native Rust HTTP client also returned
HTTP 200 and valid records from all three, using the app's TLS and HTTP policy.
These observations establish availability from this machine at that time, not an
availability guarantee or a complete audit of each provider's data sources.

| Database                                                | Result                                                                                                                                                                                                            | Decision                                                                                                                                      |
| ------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| [avtrDB](https://avtrdb.com/)                           | Existing `/v3/avatar/search/vrcx` returned HTTP 200 and a valid avatar before its agent-access restriction was discovered.                                                                                        | Already supported; no duplicate. No further automated requests after reading the restriction.                                                 |
| [VRCNDb](https://db.vrcnext.com/)                       | Existing `/api/vrcx` returned HTTP 403 with a usage-limit ban message. Without an ID, with a temporary VRCX-ID, and with that ID plus the repository Referer, every comparison returned the same 403 ban message. | Preserve existing configuration; availability could not be verified here. Do not bypass the restriction or infer that VRCX-ID is required.    |
| [AviSeek](https://aviseek.vrchatlegends.com/)           | HTTP 200; text and author queries returned valid arrays without IDs or Referer.                                                                                                                                   | Built in and enabled by default.                                                                                                              |
| [NekoSuneVR](https://vrcavatarsearch.nekosunevr.co.uk/) | HTTP 200; text and author queries returned valid arrays without IDs or Referer.                                                                                                                                   | Built in and enabled by default.                                                                                                              |
| [VRCove](https://vrcove.st/)                            | HTTP 200; text and author queries returned valid arrays without IDs or Referer.                                                                                                                                   | Built in and enabled by default.                                                                                                              |
| [Cute Avatar Database](https://avtr.icu/)               | The canonical host failed local TLS certificate validation. Its official `avtr.zuxi.dev` alias returned HTTP 403 asking for a different user-agent format, both without Referer and with the repository URL.      | Excluded pending successful verification with the fork's normal identity and valid TLS. Do not disable TLS checks or impersonate another app. |
| [VRCDB](https://vrcdb.com/)                             | Existing `https://vrcx.vrcdb.com/avatars/Avatar/VRCX` returned HTTP 200 and 1000 valid search records despite `n=1`.                                                                                              | Already supported; normalized `avatarName` for display. No default change.                                                                    |

The GitHub Referer fallback was
`https://github.com/NanashiTheNameless/VRCX-0-Nanashi`. Neither blocked service
accepted it, so no Referer fallback was added to the app. The working services
do not require it. At the maintainer's explicit request, a follow-up VRCNDb
comparison sent a single temporary random UUID in the `VRCX-ID` header, first
without Referer and then with the repository Referer. Both returned the same
HTTP 403 ban message as the no-ID baseline. No existing installation ID or
VRChat account ID was sent as VRCX-ID, and the app still omits that header.
The block prevents determining whether an ID is normally required. No test
bypassed a ban or challenge or submitted avatars or account information.

## API documentation, limits, and permitted use

- **AviSeek:** [VRCX documentation](https://aviseek.vrchatlegends.com/docs/vrcx)
  documents text, author, and optional file lookups, standard avatar arrays, and
  120 requests per minute per IP. Its [developer guide](https://aviseek.vrchatlegends.com/docs/)
  requires at least 60 seconds of catalog caching. Its [terms](https://aviseek.vrchatlegends.com/terms)
  permit personal, noncommercial integrations with credit and prohibit bulk
  redistribution, undocumented scraping, and bypassing limits. The app credits
  AviSeek in the provider name. Its catalog includes VRC Nexus results, so a
  second provider for that same source was not added.
- **NekoSuneVR:** [Public API documentation](https://vrcavatarsearch.nekosunevr.co.uk/apidocs)
  documents the keyless VRCX array endpoint and an alternative
  `/api/v1/avatars/search` endpoint returning `{data, meta}`. Public search permits
  text, author, and file queries at 60 requests per minute per IP, with limits up
  to 1000. Trusted `/v1` routes and submission routes have separate authorization
  requirements and are not used. A separate comprehensive API terms page was
  not located; use is limited to the documented public metadata search.
- **VRCove:** Its [official integration instructions](https://vrcove.st/about)
  advertise personal VRCX searches without a VRChat login. Its
  [published handler](https://github.com/Sorganeil/vrcove/blob/main/internal/server/vrcx.go)
  defines text and author array responses; file lookup is unsupported. The
  [limiter](https://github.com/Sorganeil/vrcove/blob/main/internal/server/ratelimit.go)
  allows 120 VRCX requests per ten-minute window per client. The handler requests
  five minutes of caching and does not retain VRCX-ID. The
  [project](https://github.com/Sorganeil/vrcove) is MIT licensed; that source license
  is not a license to redistribute creators' content. No separate API contract
  or service-level guarantee was found.
- **avtrDB:** The existing keyless VRCX endpoint returns avatar arrays. Its
  [FAQ](https://avtrdb.com/faq) describes personal noncommercial access and an app
  user agent with contact details, and prohibits agentic access unless discussed
  with the operator. Further automated checks must not run without that
  permission. A numeric quota was not established. This investigation does not
  claim permission for automated agent use of its API.
- **VRCNDb:** The [site](https://db.vrcnext.com/) advertises VRCX integration;
  its [FAQ](https://db.vrcnext.com/faq/) describes public metadata, creator
  opt-outs, and logging of IP, user agent, queries, and timestamps. Search does
  not advertise a required API key. A numeric public API quota or complete
  schema specification was not located; the local 403 prevented schema
  verification. Existing compatibility is retained without adding new calls.
- **Cute Avatar Database:** [Official API documentation](https://avtr.icu/docs)
  lists `/search`, other discovery routes, platform codes, and filter bitmasks.
  A successful native search response and current quota could not be verified
  here. No credentials are advertised for public discovery, but the alias
  enforces a user-agent rule that rejected the fork's normal contact format.
  Comprehensive API usage terms were not established. Its two hostnames are one
  service, not two providers.
- **VRCDB:** Its [documentation](https://vrcdb.com/documentation) advertises name
  and creator searches and VRCX integration, but intentionally omits internal
  API details. The existing endpoint returned a raw avatar array without
  authentication. A documented numeric API quota was not found. Its
  [privacy policy](https://vrcdb.com/privacy-data-protection) describes IP and
  user-agent processing for anti-abuse and no tracking cookies. A separate API
  terms contract was not located.

## Additional candidates

| Candidate                                                          | Decision                                                                                                                                                                                                                                                                                                                                           |
| ------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [avtr.zip](https://avtr.zip/developers)                            | Has a documented JSON API with cursor pagination, author and image queries, and OAuth. New integrations are instructed to use tokens immediately; anonymous access is being retired and may require a challenge. Defer until a registered public OAuth client and user consent flow exist. Do not embed a client secret or scrape anonymous pages. |
| [KitsuneDB](https://avtr.fumikoecho.net/)                          | Advertises avatar/world discovery and VRCX compatibility, but the site returned an origin timeout (HTTP 522) here. No working documented endpoint was verified; excluded for now.                                                                                                                                                                  |
| [ROSE FISH](https://database.theziver.com/)                        | A legitimate curated community catalog, but no documented avatar search API or native provider endpoint was found. Excluded rather than scraping HTML or copying its catalog.                                                                                                                                                                      |
| [VRC Nexus](https://vrc-nexus.com/)                                | AviSeek already documents coverage of its index. No separate documented, verified public VRCX endpoint was located; avoid an overlapping additional provider.                                                                                                                                                                                      |
| [just-h.party](https://github.com/vrcx-team/VRCX/discussions/1819) | The upstream VRCX maintainer confirms the service was shut down. Existing migration away from its old URL remains in place.                                                                                                                                                                                                                        |

To repeat the three additional providers' native HTTP check manually, run
`cargo test -p vrcx-0-vrchat-client --lib live_optional_avatar_provider_searches_without_ids_or_referer -- --ignored --nocapture`.
It contacts only the three documented optional public endpoints; ordinary unit
tests use no live providers. Do not extend automated checks to avtrDB without
the operator's permission.
