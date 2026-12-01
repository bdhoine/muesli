# 0015. Windows has no calendar integration

- **Status:** Accepted
- **Date:** 2026-11-19 (Windows support in the refinement)

## Context
macOS reads the system calendar (EventKit). Windows has no local, system-wide calendar a desktop app can read: calendars live in each mail client or in the cloud.

## Decision
Windows detects meetings from the microphone and Teams only, titled "Call" or "Teams call". A meeting without call audio (in person) is never suggested; start it by hand.

## Consequences
- Microsoft Graph would cover Microsoft 365 only and needs a registered cloud app, a sign-in and a network connection, which contradicts "no account, nothing leaves your computer" (ADR 0004, 0006).
- Classic Outlook (COM) works but the new Outlook cannot be scripted; the Store appointment API is not filled by the new Outlook.

## Alternatives considered
Microsoft Graph, Outlook COM, the Windows appointment store (see Consequences).

## Sources
`docs/PLATFORMS.md` (section 1, "Calendar detection"); `docs/REQUIREMENTS.md` (A9b).
