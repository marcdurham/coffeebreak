# Changelog

All notable changes to this project are logged here as they happen.
Newest entries at the top. Format: `YYYY-MM-DD HH:MM` (local time) —
short description.

## 2026-12-16

- 21:00 — `OVERPASS_ENABLED=false` turns the Overpass POI layer off (default: on). With it off, `/api/overpass/places` answers an empty list without querying Overpass or filling its cache, `/api/health` skips the `overpass` check so an Overpass outage can't fail it, and the new public `GET /api/features` reports `{"overpass_enabled": …}` so the frontend can hide the Discover button (next commit). Also fixes a clippy `sort_by` lint in the activity log query.
- 21:03 — The map and list screens read `GET /api/features` on load and hide the Discover button, its first-use tip and the "Discovery is off" search note when the Overpass layer is disabled (until the answer arrives, the button stays hidden).

## 2026-12-03

- 13:38 — Admin **Activity log** (`/admin/log`, linked from the Admin menu as "Activity log" and "Sign-in log"): one page listing everything people do, newest first, with category chips (Sign-ins, Accounts, Places, Ratings, Saved, Invites, Admin), text search over people/places/IPs, "Load older events" paging, and tap-to-expand rows showing exact time, IP and device. Backed by a new self-contained `event_log` table (no foreign keys, names copied in, so entries survive deletions and can move to their own database) and `GET /api/admin/events`. The migration back-fills it from existing history (accounts, logins, failed logins, profile changes, places, edits, deletions, ratings, invites). Newly logged events that weren't recorded anywhere before: failed sign-ins for unknown usernames, sign-outs, registrations, Google sign-in/registration/link and failures, place deletes, OpenStreetMap promotions, saves/unsaves, invite create/rename/revoke, wrong-current-password attempts, and admin export/import/user deletion (a deleted account's history previously vanished with it).
- 08:52 — Overpass now has fallbacks: `OVERPASS_URL` accepts a comma-separated list, tried in order with a 20s per-endpoint timeout (default: overpass.kumi.systems, then overpass-api.de, then overpass.private.coffee). `/api/health`'s `overpass` check probes every endpoint and passes if any answers, listing each one's result. Overpass's HTML error pages (served with a 200) now surface their real message instead of a JSON parse error.

## 2026-10-09

- 00:20 — `deploy.sh` now defaults to `marc@ovh.xf2.us`, uses a separate docker context per target host (the old shared `service-break-prod` context pointed at birch, so deploying to any other host silently went there), and checks that the remote Docker daemon is reachable before building. New `scripts/setup-server.sh` does the one-time sudo prep on a host (docker group, snap `docker` on the SSH PATH).

## 2026-10-06

- 00:04 — `GET /api/health` is now a real readiness check: it checks the database migrations, loads a sample place, reads the Overpass cache, loads the z0 map tile through the tile proxy (verifying it's a PNG), and runs small live Overpass and Nominatim queries. Each check has an 8s timeout; returns 200 `{"status":"ok"}` only when all pass, otherwise 503 with per-check details.

## 2026-09-26

- 22:44 — Fix map tiles 404ing in production: the nginx `.png` static-file regex location was catching `/api/tiles/*.png` ahead of the `/api/` proxy; made the proxy location `^~` so API paths always reach the backend.
- 22:45 — Returning users who never made the location choice now see onboarding once more to pick "Use my location" or a spot on the map (previously they silently kept location on).
- 22:30 — Location sharing is now optional. Onboarding offers "Use my location" or "Pick a spot on the map instead" (the map picker); without location, distances are measured from the picked spot (stored as `sb_spot`, falling back to downtown Seattle). A new map button re-picks the spot; the locate button opts in to geolocation; the Add form's "Use my current location" now opts in and fills once the location arrives. A failed/denied lookup turns the opt-in back off with a toast. Existing users who started before this see onboarding once more to make the location choice.

- 21:55 — Fix PWA blank-screen after deploys: nginx now sends `no-cache` for index.html/sw.js/manifest, long-lived caching for hashed wasm/js/css, and a real 404 (not the SPA index.html) for missing assets; service worker (v2) fetches the shell with `no-store` and never caches an HTML fallback under an asset URL. Added a boot-rescue panel that appears if the app hasn't mounted after load or on a Rust panic, showing error details with Reset & reload (unregisters SW, clears caches).

- 17:24 — Rename the app from Service Break to Coffee Breaks in all user-facing text (page title, PWA manifest, onboarding, share/invite text, admin backup filename) and docs; example domain is now coffeebreaks.fyi. Internal names (DB, containers, crates) unchanged.

## 2026-07-19

- 14:39 — Extended the OpenObserve logging from earlier today with four more event types: review creation (with clean/coffee/food scores), admin actions (backup export/import with row counts, user edits listing which fields changed, user deletion), invite issuance and redemption (the invite code now appears on both the issuing and the registering log line), and a brute-force signal — `db::count_recent_failed_logins` checks an account's `user_activity` history after each failed login and logs a warning once 5 failures land within 15 minutes. Verified end-to-end against a real OpenObserve container (queried `_search` and confirmed all four new event types and their fields).
- 14:15 — Added structured logging shipped to [OpenObserve](https://openobserve.ai/): a new `openobserve` container in `docker-compose.yml` (not profile-gated, so it starts with plain `docker compose up -d`), a background JSON-batch shipper (`backend/src/telemetry.rs`, enabled only when `OPENOBSERVE_URL` is set — stdout logging is unaffected either way), and `tracing-actix-web`'s `TracingLogger` middleware for a log line on every REST request (method, route, status, latency). Added explicit log events for login/failed-login (all three failure reasons), registration, Google sign-in/link/unlink, place create/update/delete, and tile cache hit/miss/eviction/errors. See the new "Structured logging (OpenObserve)" section in `DEPLOY.md`.
- 09:22 — Tapping Edit on an unvisited (Overpass) place while signed out now takes the user to the sign-in page instead of just flashing a "Sign in to save places" toast, and brings them back to editing that exact place after they sign in. New URL route `/poi/:kind/:num/edit` (`Route::PoiEdit`) carries the intent: signed out it renders the sign-in page (password sign-in resumes in place; the Google OAuth round trip returns via a `sessionStorage` path that `/oauth-complete` honors for this route), signed in it promotes the POI and opens the place with the edit form already open (new one-shot `start_editing` prop on `DetailView`). Save/Rate while signed out also now actually show the Account page — the POI overlay used to stay on top of it.
- 01:56 — Tapping an unvisited (blue/gray Overpass) map pin now shows the same compact bottom tile app places get — badge, name, type, distance, and a "Directions to …" button — with the pin highlighted, instead of jumping straight to the full-page preview; tapping the tile opens the full preview (`PoiDetailView`), and empty-map taps, closing, selecting an app place, or turning discovery off all dismiss it.
- 01:55 — Halved the gap between the featured card's Directions button and the tab bar (card anchored at 86px instead of 100px above the bottom; the Discover/recenter buttons and the discover tip shift down to match).
- 01:43 — Moved the OSM map-tile cache from Postgres to a disk-based LRU cache (new `backend/src/tile_cache.rs`): tiles now live as `{z}/{x}/{y}.png` files under `TILE_CACHE_DIR` (default `./tile-cache`, gitignored) with file mtime as the fetch time for the same 30-day TTL and stale-if-upstream-down behavior, capped at `TILE_CACHE_MAX_MB` (default 512) with least-recently-used tiles evicted from disk when over budget; the index is rebuilt by rescanning the directory on startup. The `map_tiles` table is dropped (new migration), and docker-compose mounts a `tile-cache` volume so the cache persists across deploys.
- 01:33 — Invitation links now land straight on the Create-an-account page: a first-time visitor opening `/register?code=…` (or returning from the Google OAuth round trip) registers before the onboarding screen — and its "Enable location & explore" ask — appears, instead of being asked to turn on location first. The register page also now gently recommends Google sign-up: invite code on top, "Continue with Google" as the primary button with a "Recommended — one tap, and no new password to remember" note, and the username/password form below an "or create an account with a password" divider (new `.auth-divider` style); the password path is unchanged when Google OAuth isn't configured.
- 01:30 — Updated the stale Overpass viewport-cap test, doc comment, and `AGENTS.md` from 100 to the 250 the query has actually used since the grid-based marker-density change, fixing the failing `overpass_places_caps_at_100_nearest_to_center` test (now `…caps_at_250…`).
- 01:28 — Fixed the outstanding clippy warnings: unused `user_id`/`code` bindings in `edit_user_view.rs` and `backend/tests/api.rs` (redundant `seed_invite` calls removed — `register()` seeds its own), and a needless explicit lifetime on `map_view.rs::grid_thinned`.

## 2026-07-18

- 19:30 — Added an Overpass API (OpenStreetMap) POI layer to the map and list views: nearby fast food, cafés, stores, malls, and parks that no one has added to the app yet show up as blue/gray pins/cards alongside the existing brown app places, capped at 100 per viewport (nearest to center) and cached per geohash tile (`overpass_tiles`/`overpass_pois`, 7-day TTL) so repeated panning doesn't hammer the Overpass API. Tapping one opens a lightweight preview (`PoiDetailView`); saving, rating, or editing it promotes it into a normal `places` row (`source = 'overpass'`) and links the cache row via `app_place_id` so it's excluded from future Overpass results without ever being deleted. New `PlaceType::FastFood`, a new "Show unvisited places" toggle (on by default) and the place-Type filter (both moved from the map/list chip bars into the Filter modal), and search on both screens now matches Overpass POIs too. New backend endpoints `GET /api/overpass/places` and `POST /api/overpass/places/promote`; see the "App places vs Overpass POIs/Places" section in `AGENTS.md` for the full model.

## 2026-07-16

- 23:05 — Added explicit `padding: 15px 14px` to `.delete-btn` so the delete button has consistent internal spacing with other action-row buttons regardless of CSS specificity.


- 21:30 — Added an account activity log: the last 50 logins, failed logins, profile changes (username/password/admin flag/name — by the account or an admin), place edits, and ratings for a user. Admins reach it via a "View activity" button on the Edit user page (`/users/:id/activity`); users reach their own via "My activity" on the Account page (`/activity`). New `user_activity` table plus `GET /api/auth/activity` and `GET /api/admin/users/{id}/activity` endpoints; place edits and reviews are merged in from their existing tables rather than duplicated.

- 20:24 — Softened bathroom-focused UI text across the app: manifest description now leads with "breaks" not "pit stop", onboarding feature icon/text changed to clean_hands + "Clean, comfortable places", edit form label shortened from "Bathroom distance from door (ft)" to "Distance to restroom (ft)", add form label softened from "How far is bathroom from the door?" to "How far is the restroom from the door?"

- 23:45 — Added a confirmation dialog modal to the Delete button on /page. Clicking Delete now shows a centered "Delete place?" dialog with Cancel and Delete actions instead of deleting immediately; the Delete action is disabled while the request is in flight.


- 21:51 — Aligned `.composer-actions` gap to `9px` to match `.action-row`; both are button rows and should use the same spacing.
- 21:51 — Moved `.action-row` scrollbar-hiding `padding-bottom: 2px` to a zero-height `::after` pseudo-element so it doesn't create stray whitespace when buttons wrap to multiple lines.
- 21:50 — Removed speculative "Base .rate-btn (outside action-row)" row from STYLE-GUIDE button padding table; no .rate-btn exists outside .action-row in the codebase.
- 21:49 — Removed dead `padding: 15px 14px` from base `.rate-btn`; the action-row selector already sets it and every rate-btn lives inside an action-row.
- 21:49 — Updated styles-audit.md token table and contrast analysis to reflect current `--muted` (#6b5a48) and `--accent` (#934228) values; marked WCAG AA fixes as resolved.
- 21:45 — Standardized /place action-row button padding to `15px 14px` for all buttons (directions-btn and rate-btn) so Share/Delete buttons have consistent internal spacing with Map/Rate/Edit. Added `flex-wrap: wrap` to `.action-row` so buttons can float down to next line when no horizontal room. Documented both rules in STYLE-GUIDE.md.
- 21:30 — Fixed mobile overflow on /place action-row (Share/Delete buttons going off-screen): added `overflow-x: auto` with hidden scrollbar to `.action-row`, flex-basis constraints to button children, and text-overflow ellipsis for friend names/subtitles in account view. Added frontend style guide (`frontend/STYLE-GUIDE.md`) covering design tokens, spacing system, button sizes, typography scale, contrast requirements (WCAG AA), and component patterns; referenced it in `AGENTS.md`.
- 20:50 — Made Add tab button match other tabs (icon + label, no circle wrapper); removed dead `.tab-add-btn` CSS.
- 20:43 — Frontend style audit fixes: darken --muted (#8a7863→#6b5a48) and --accent (#c05f38→#934228) to pass WCAG AA 4.5:1 contrast; add icon size (.mi-sm/md/lg), avatar scale, and spacing utility classes; standardize .screen-title (28px), .screen-sub margin, .submit-btn / .alt-auth-btn heights; replace inline style="margin-*" across all component views with CSS classes.
- 03:05 — Fixed Users and Edit User pages layout: back button and title were squished inline; now matches /change-password with title on its own line and "Back to users" button below.

## 2026-07-15

- 11:11 — Added UX improvement analysis with three HTML files documenting issues found by comparing current implementation against design mockup. Includes visual comparisons, step-by-step implementation guide, and exact code changes reference.
- 17:00 — Removed `[[proxy]]` block from Trunk.toml; it conflicted with `--proxy-backend` by registering `/api/*` twice and panicking axum on startup.
- 20:17 — Fixed button text that didn't match its destination: Users page "Back to users" now says "Back to admin", and Account page's duplicate "Your name" section title is now "Your invitation name".
- 16:30 — Fixed EditUserView panic when navigating back from the edit page. The component was panicking because Yew hooks (use_state, Callback::from) were defined after an early return when not on the UserEdit route. Restructured so all hooks are initialized first, then check user_id_opt and return early if None.

## 2026-07-14

- 23:45 — Added admin user edit page with password reset and delete endpoints
- 23:07 — Simplified `auth::me` to use `.unwrap_or_default()` instead of match (clippy `manual_unwrap_or_default`).

## 2026-07-12

- 13:45 — Added a show/hide password toggle to the login form on `/account`, using the same `password_field` helper as the change-password section.

## 2026-07-11

- 00:50 — Added rename_invite_authorization test covering inviter/redeemer/unauthorized access to PUT /api/invites/{code}/name; fixed clippy format! suggestion.

- 00:45 — Added tests for partial given_name profile update, duplicate username rejection, and admin invite limit bypass. All 48 backend tests pass, workspace clippy-clean.

- 16:00 — M4 frontend complete (share place URI): Place Detail view now has a Share button in the action row that copies the current URL to clipboard via Web Clipboard API and shows a toast confirmation.

- 15:45 — M3 frontend complete (invite revocation UI): Account view now shows a Revoke button on each pending invitation; clicking it calls the new DELETE endpoint and refreshes the list with a toast.

- 15:30 — M3 backend complete (invite revocation): added `DELETE /api/invites/{code}` endpoint with migration for `is_expired` column on invitations table.

- 15:10 — M2 complete (revised invite limits): confirmed constants are already set to 25/day (new) and 100/day (old), backend enforcement uses them, updated comments and DEPLOY.md.

- 14:50 — Frontend for M1 (user given/family name fields): Account page now displays Given Name and Family Name inputs with a Save Profile button; loads names from `GET /api/auth/me` on sign-in; added `get_me()` and `update_profile()` API functions.

- 14:30 — Backend for M1 (user given/family name fields): migration `20260711140000_user_names.sql`, updated `UserRow` and all user queries, added `PATCH /api/auth/profile` endpoint with partial-update logic, extended `GET /api/auth/me` to return the new fields. Fixed invite-limit tests to use the new constants.

- 23:10 — Changed invitation limits per TODO #2: new accounts can send 25 invites/day immediately (no more 24-hour wait), and accounts older than 24 hours get 100/day. Admins bypass the limit entirely.

- 22:45 — Added show/hide password toggles (eye button) to the Password and Confirm password fields on `/register`, matching the existing toggle on the Account page's change-password section.

- 22:23 — Fixed admin accounts unable to create invite codes on fresh installs:
  `create_invitation` now skips the 24-hour age gate for admins, since they're
  auto-created at startup and need to invite immediately.

- 21:05 — Added /users page (admin-only) listing all accounts with a link from the admin menu.

- 20:40 — Renamed the admin-flag migration `20260711120000` →
  `20260711130000` to avoid a version collision with a same-numbered
  migration that landed on main.
- 20:33 — Added `scripts/change-password.sh <user> [password]` (TODO 117
  done): prompts with hidden input when the password is omitted, hashes it
  locally via the new `hash-password` backend binary (same Argon2 code the
  server uses), and applies the UPDATE to the running docker Postgres —
  also revoking the user's sessions. Works against production by setting
  `COMPOSE="docker --context service-break-prod compose …"`; documented in
  DEPLOY.md.
- 20:24 — Added the admin page to the frontend (TODO 120 done): signing in
  as an admin shows an Admin button on the Account page leading to
  `/admin`, where one button downloads the full backup as a JSON file and
  a paste-area imports one back — restored accounts' newly generated
  passwords are listed once after the import. Documented the admin
  account, its default password, and the export → re-deploy → restore
  flow in README.md and DEPLOY.md.
- 20:13 — Added admin accounts to the backend: an `is_admin` flag on users
  (migration `20260711130000`), an `admin` account auto-created at startup
  with the documented default password ("I brake for coffee" — change it!),
  and admin-only `GET /api/admin/export` / `POST /api/admin/import`
  endpoints. Export is one JSON document of all data minus sessions and
  password hashes; import restores it wholesale (ids preserved), recreating
  missing accounts with freshly generated random passwords that are
  returned once in the response. Sessions/`/me` now carry `is_admin`.
- 20:30 — Removed the completed invitation tasks (100-106, 116) from
  TODO.md and documented the new invite rules in DEPLOY.md (7-day code
  expiry, 24-hour wait and 5/day limit for senders, with a psql backdate
  snippet for bootstrapping the first account).
- 20:25 — Added a dedicated "Create an account" page at `/register`:
  username, password + confirm-password fields, and the invite code —
  pre-filled when the page is opened from an invitation link
  (`/register?code=XYZ`, which shared invites now point at). The Account
  page links to it when signed out; signed in, it gained an "Invite your
  friends" button (the Invite tab left the tab bar), a friends &
  invitations list with pending/expired/joined status, who invited you,
  and an editable name for your own invitation.
- 20:13 — Hardened invitations: codes now expire after 7 days, each user
  may send at most 5 per day, accounts younger than 24 hours can't invite
  yet, and codes are just the 8-character code (no `BREAK-` prefix).
  Invitations gained a name field — set by the inviter, editable by the
  invited user once registered (`PUT /api/invites/{code}/name`) — and
  `GET /api/invites` now returns a full overview (who invited you, your
  invitation's name, and each sent invite's pending/expired/joined status).
  The Invite page says "Invite your friends", labels the code "One time
  use code", takes an optional friend's name, and mints a fresh code after
  every copy or share.
- 20:12 — Reworked the top filter chips on the map and list screens:
  the six place-type chips (Shop, Store, Mall, Park, Public, Hall) are
  now tucked behind a single "Type" chip that expands them on tap, and
  the top level instead shows what places offer — Restroom, Coffee,
  Food, Seating — all selected by default. Deselecting chips narrows to
  places offering at least one of the remaining selections, via a new
  `amenities` parameter on `GET /api/places` (`&&` overlap on the
  existing `places.amenities` column; no schema change). Covered by a
  new `#[sqlx::test]` and shared-crate unit tests (TODO 113).
- 19:30 — Refreshed the onboarding (main entry) copy: tagline is now
  "find places for refreshment", headline "Good places to take breaks",
  intro "Places with coffee, food, bathrooms, places to sit at shops,
  stores, malls, parks & more", and the feature bullet reads
  "Cleanliness ratings" (TODO 112).
- 19:25 — Changed the app's main logo glyph from `wc` to `coffee`
  (onboarding badge, desktop nav-rail logo) and redrew the PWA icon
  (icon.svg + regenerated icon-192/512.png) as a steaming coffee cup
  in the same palette (TODO 107).
- 20:18 — Places are now editable by any logged-in user, with a full audit
  trail: `PUT /api/places/{id}` diffs the submitted fields against the
  stored row and writes one row per changed field to the new `place_edits`
  table (field, old/new value, editor, timestamp);
  `GET /api/places/{id}/edits` serves the history. The place detail page
  gained an Edit button (opens a prefilled full-screen editor; asks
  logged-out users to sign in) and a public "Change history" section. An
  unchanged address keeps the stored coordinates without re-geocoding;
  a no-op save writes no audit rows.
- 20:08 — Ratings are now aspect-specific: reviews keep the required
  bathroom-cleanliness score and can optionally score Coffee and Food
  (1-5, new nullable `coffee`/`food` columns on reviews). Place summaries
  expose per-aspect averages (`coffee_avg`/`food_avg`); the detail page's
  breakdown shows a bar per rated aspect, review cards show aspect chips,
  and the add-place form and review composer grew optional Coffee/Food
  pickers (tap the selected score again to clear it).

## 2026-07-10

- 20:35 — Containerized the app: multi-stage Dockerfiles for the backend
  (Rust build → slim Debian runtime) and frontend (Trunk wasm build →
  nginx serving the SPA and proxying `/api`), wired into
  docker-compose.yml behind an `app` profile so plain
  `docker compose up -d` still starts only Postgres;
  `docker compose --profile app up --build` runs the full stack on
  http://127.0.0.1:8080.
- 16:53 — Added an Account page (sign in / create account / sign out) and
  a sixth tab for it; the Add form, review composer and save button now
  ask logged-out users to sign in and route them to the Account page.
  Verified the whole flow end-to-end in the browser.
- 16:17 — Added user accounts to the backend: register/login/logout/me
  endpoints with Argon2 password hashing and 30-day bearer-token sessions;
  adding places, posting reviews, and saving/unsaving now require login,
  and new reviews are attributed to the account's username (older rows
  keep their anonymous scout names).
- 15:46 — Merged branch `geo-ux` into `main`; removed all completed items
  from TODO.md (the list is now empty).
- 15:37 — Merged branch `nav-invite` into `main`.
- 15:36 — Merged branch `place-model` into `main`.
- 15:35 — Distance filter now spans 1-100 mi on a logarithmic scale; the
  map's recenter button hugs the bottom-right corner (above the featured
  card when one is showing); the map picker shows the user's live location
  when they're sharing it.
- 15:34 — Added client-side routing (yew-router) with a URL per page and
  per-place deep links, plus a new Invite page reachable from the tab bar.
- 15:32 — Renamed "stop"/"stops" to "place"/"places" throughout the UI,
  API errors, and demo data; replaced business-category place types
  (Coffee, Grocery, Bookstore, Gas, Restroom) with generic venue types
  (Shop, Store, Mall, Public, Hall); added a multi-select amenities field
  (Restrooms, Coffee, Food, Groceries, Seating, Parking); and changed
  "Purchase required?"/"Code required?" from booleans to a three-state
  Yes/No/Don't know `Requirement`. Added migration `0002` to convert
  existing data and a new `amenities` column.
- 13:57 — Added this changelog and updated AGENTS.md to require dated
  entries alongside commits.

## Earlier

- Made the UI responsive with a mobile-first layout.
- Added map point-picking so a new place can be created without an address.
- Added "Show on map" to places.
