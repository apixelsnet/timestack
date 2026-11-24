# 04 — Google accounts

Phase 1.

## Scope
- Desktop sign-in: browser, loopback redirect, OAuth with PKCE. No server.
- Google Calendar: calendar list, events with sync tokens, writes (create, update, delete, respond).
- Tokens in Windows Credential Manager.

## Notes
- Client ID is set at build time (`TIMESTACK_GOOGLE_CLIENT_ID`); without it the Add account dialog says Google sign-in is not available in this build.
- Every 2 minutes the agent asks what changed (one small request when nothing did).
- Gmail arrives in 14.

## Done when
A Google account adds, its calendars appear in a space, and an edit in either place shows in the other within 2 minutes.
