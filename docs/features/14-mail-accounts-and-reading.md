# 14 — Mail accounts and reading

Phase 2.

## Scope
- Gmail API, Microsoft Graph mail, IMAP (IDLE) for everything else.
- Folders, labels, conversations; safe HTML (ammonia), remote images off by default; offline store; full-text search.

## Notes
- Bodies are cleaned when they arrive, so opening an email takes at most 50 ms. Lists draw only visible rows.

## Done when
Three account types read, search 100,000 emails in under 50 ms, scroll at 60 fps.
