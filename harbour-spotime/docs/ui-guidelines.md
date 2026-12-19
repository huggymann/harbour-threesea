# UI guidelines — making Spotime feel like a Jolla app

Goal: Spotime should feel at home among Sailfish's own apps. No custom
widgets, colours, fonts or animations where Silica has an answer. When in doubt, copy what Jolla
does. Sources are listed at the end; re-check them before building a new page.

## Ground rules

- **Silica only.** `Page`, `Dialog`, `SilicaListView`, `SilicaFlickable`, `ListItem`,
  `PullDownMenu`/`PushUpMenu`, `ContextMenu`, `RemorseItem`/`remorseAction`, `ViewPlaceholder`,
  `PageHeader`, `DialogHeader`, `SectionHeader`, `DetailItem`, `TextSwitch`, `ComboBox`,
  `TextField`/`TextArea` with `EnterKey`, `IconButton`, `CoverBackground`/`CoverActionList`.
- **Theme for everything.** Colours (`Theme.primaryColor` for interactive, `Theme.highlightColor`
  for static text/headers, `Theme.secondary*` for less important), sizes (`Theme.fontSize*`,
  `Theme.itemSize*`, `Theme.iconSize*`), spacing (`Theme.horizontalPageMargin` left/right,
  `Theme.paddingSmall/Medium/Large`). Never hard-code pixels or colours. Pressed state →
  highlight colours. Must look right in light and dark ambiences.
- **Theme icons** (`image://theme/icon-m-…`) before own icons. Own icons only where the theme has
  none (e.g. delivery/read state), drawn in the same monochrome style and tinted via Theme.
- **Navigation:** page stack + swipe back. No hamburger menus, no tab bars, no floating action
  buttons. Avoid deep stacks; `pageStack.replace()` for flows (onboarding).
- **Long lists of names** (contacts, choosing a chat or members) get a `SearchField` in the list's
  header, narrowed by `ListFilter` in the model (`currentIndex: -1`, or the first row takes the
  field's focus). The Search page finds chats and contacts by name through the core (`findChats`),
  above the messages.
- **Pulley menus:** ≤ 4 items (Jolla apps use 1–3); most-used item closest to the list. One
  exception: the chat's attachment menu (push-up) has up to six. Silica's image, video and content
  pickers are separate pages, and one picker for all would put a step before the photos.
  What gives way on the chat list stays one swipe away on the Contacts page: New distribution list
  while offline or with an app lock, and offline with an app lock also New group, for which the
  Contacts page's Refresh (no use offline) makes room.
  Pulleys are for **actions**. Details of the current object (e.g. the contact of a chat) are an
  **attached page** (`pageStack.pushAttached`), reached by swiping left — like Jolla Messages.
- **Dialogs:** accept = swipe forward / DialogHeader, cancel = swipe back. No OK/Cancel buttons.
- **Lists with a header whose height changes** get `components/StayAtTop.qml`: ListView leaves
  `contentY` alone when its header grows, and a list resting past its top has a pull-down menu
  that doesn't open. `scripts/test-pages.sh` checks where lists come to rest.
- **Destructive actions:** `remorseAction`/`RemorsePopup`, never a confirmation box.
- **Every scrollable view** gets a `VerticalScrollDecorator`. Empty views use `ViewPlaceholder`
  with text + hint.
- **Text input:** `label` and `placeholderText`, `EnterKey.iconSource`/`onClicked`.
- **Orientation:** `allowedOrientations: Orientation.All` on content pages; check landscape.
- **Display cutouts (notch):** Silica 5.1 handles them itself for standard layouts (verified in
  the SDK target's `Page.qml`/`PageHeader.qml`): in landscape every page is shrunk and shifted
  away from the cutout (`CutoutMode.AvoidLandscapeCutout` is the window default), and in upright
  portrait `PageHeader`/`DialogHeader`, pulley menus and remorse popups pad themselves by the
  public `Screen.topCutout.height`. A **custom** top layout (chat header, profile card, PIN
  entry) gets no padding in portrait: add `components/CutoutInset.qml`'s `inset` to its top
  spacing. Full-screen media pages set `cutoutMode: CutoutMode.FullScreen` like Gallery and keep
  controls centred/at the bottom. Never `Screen.safeAreaMargins` (doesn't exist on Qt 5.6) or
  model-specific pixel constants; the emulator has no cutout, so this needs a device check.
- **Cover:** summary (unread count, latest senders), one or two `CoverAction`s (e.g. new
  message). Plain `Label`s. Model: `jolla-notes/cover/NotesCover.qml`; the count up left with its
  label beside it and the list under it as on Jolla's Email cover. Its background is the launcher
  icon's picture in one colour (`qml/components/CoverSea.qml`, user 2026-11-18): three waves in
  `Theme.highlightBackgroundColor` at half of `Theme.opacityLow` (the colouring is Harpoon's;
  at its full strength it glowed on a phone; Settings → Cover offers the text's colour instead
  and the waves always low or always high), the
  first under the count, the second carrying the list, the third the cover actions, the icon's
  bubble afloat on the first at the right, sunk and leaning as on the icon. The two upper waves
  rise a row for every chat listed (one short glide, only while the cover is seen); with nothing
  unread the sea is at its lowest and the state ("No new messages", "Offline"…) stands where
  the count does.
- **Strings:** `qsTrId("spotime-…")` with `//%` engineering English (Jolla style, id-based).
- **Settings:** in-app settings page from the pulley (Harbour forbids `com.jolla.settings`
  plugins). A jolla-settings entry can be added later for the non-Harbour build.

## Harbour-allowed QML imports (docs.sailfishos.org → Harbour → Allowed APIs)

Allowed: `Sailfish.Silica`, `Sailfish.Pickers`, `Sailfish.Share`, `Sailfish.Secrets`,
`Sailfish.Crypto`, `Sailfish.Media`, `Sailfish.Contacts` (last ones: no compat guarantee),
`Amber.Mpris`, `Nemo.Notifications 1.0`, `Nemo.DBus 2.0`, `Nemo.Configuration`,
`Nemo.Thumbnailer`, `Nemo.KeepAlive 1.2`, `Nemo.Time`, `org.nemomobile.contacts`,
`QtMultimedia ≤ 5.6`, `QtQuick ≤ 2.6`.
**Not allowed:** `Sailfish.Gallery`, `Sailfish.Silica.private`, `com.jolla.*`,
`Nemo.FileManager` → anything we want from those must be rebuilt from Silica/QtQuick.

## Screen-by-screen patterns

Where CLAUDE.md Phase 4.5 is more specific (user decisions), it wins over this table.

Jolla's Messages, People, Email and Phone UIs are **closed source**, so for messaging layouts we
follow the community apps that deliberately mimic Jolla Messages (Whisperfish, Fernschreiber),
and the open Jolla apps (Notes, Gallery, Camera, Weather) for everything else.


## Sources

- Silica reference and pitfalls: https://sailfishos.org/develop/docs/silica/ ,
  https://sailfishos.org/develop/docs/silica/sailfish-application-pitfalls.html
- UI docs and Definition of Done: https://docs.sailfishos.org/Develop/Apps/UI/
- Harbour allowed APIs/permissions: https://docs.sailfishos.org/Develop/Apps/Harbour/
- Notifications: https://sailfishos.org/develop/docs/nemo-qml-plugin-notifications/
- Pickers: https://sailfishos.org/develop/docs/sailfish-components-pickers/
- KeepAlive: https://sailfishos.org/develop/docs/nemo-keepalive/
- Secrets/Crypto: https://sailfishos.org/develop/docs/sailfish-secrets/
- Jolla open-source apps: https://github.com/sailfishos (jolla-notes, jolla-gallery,
  sailfish-components-gallery, jolla-camera, sailfish-weather, commhistory-daemon — all BSD/LGPL)
- Whisperfish (AGPL): https://gitlab.com/whisperfish/whisperfish ;
  Fernschreiber (GPL): https://github.com/Wunderfitz/harbour-fernschreiber
  — check each project's licence before reusing code, and credit what is reused.

- Mentions in bubbles: "@Name" in bold and `Theme.highlightColor` (user request, to catch the
  eye). Silica's link parser is private (not Harbour-allowed), so a hidden `LinkedLabel` finds
  the links and a `Text` with `StyledText` shows them with the mentions marked
  (`Format.markMentions`, names HTML-escaped).

## Spotime's pages (as they land)

| Page | Look | Model |
|---|---|---|
| Start-up / Login | `PageHeader`-less centred column: the app's name, the disclaimer, the core's state, and (Phase 1) the Client ID setup with a link to the Developer Dashboard | Jolla's first-run screens |
| Home | `PageHeader` "Home"; sections (playlists, recently played, top) as `SectionHeader`s over `JsonListModel` lists | jolla-notes home |
| Search | `SearchField` in the header, results as rows with album art, title and artists; tapping plays (Premium) or opens the item | Fernschreiber search |
| Library, Playlist, Album, Artist | `JsonListModel` rows with a pulley (`PullDownMenu`/`PushUpMenu`) for save/unsave and add-to-playlist | Jolla Music's lists |
| Player / Queue | `PageHeader` with the track, `Slider` for position, transport buttons; the queue as a list with the current row highlighted | Sailfish.Media's player |
| Offline | list of stored tracks with their size and a remove action; a storage-limit `Slider` in Settings | — |
| Devices (free accounts) | `JsonListModel` of Connect devices, a "Transfer playback here" action, a Premium banner | — |
| About | version, licences (`LICENSE`, `THIRD-PARTY-NOTICES.txt`), the unofficial disclaimer, credits | Jolla apps' About |
