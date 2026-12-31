# Desktop contract

The local main window invokes named commands. Data uses camelCase JSON. The Rust model and TypeScript interfaces define exact shapes.

| Operation | Input | Result |
| --- | --- | --- |
| Load | None | Validated library or recovery error |
| GitHub login | Explicit user action, no arguments | Browser sign-in through GCM, then sanitized local discovery or an error |
| Cancel login | No arguments | Stop the active GCM sign-in if present |
| Add folder | Native multi-folder picker, even with zero profiles | Updated library, new IDs and per-folder errors, or null on cancellation |
| Save or remove profile | Validated profile or ID and references | Updated library |
| Forget repository | Registered ID | Updated library |
| Refresh | Progress channel, optional subset of registered IDs | Tool status, global Git identity, saved GitHub labels, individual repository outcomes and elapsed time |
| Preview | Nonempty selections with unique repository IDs, a shared profile ID and per-folder remote and push opt-in | Per-repository error or single-use ticket, current and proposed fields and sanitized destinations |
| Apply | One previously reviewed ticket | Fresh inspection and per-field results, or stale preview error. Other tickets remain independently reviewable. |

Only the backend selects paths, Git keys, commands and executable locations. Raw process output and helper commands stay in Rust. Recognizable credential formats are rejected during metadata validation. The UI ignores events superseded by newer mutations.

An explicit refresh subset must contain unique, registered IDs. A null subset refreshes all registrations. Preview accepts at most 512 selections. A new review replaces the previous batch. Tickets expire together 30 minutes after review finishes. A changed library on disk blocks Apply and requires reopening. A saved assignment can still have unresolved effective settings, so the UI checks the outcome fields before showing success.

Profiles accept an optional username independent of an SSH alias or an account label. Global identity reads only user.name, user.email and an explicit user.username. No provider is inferred from an email address.
