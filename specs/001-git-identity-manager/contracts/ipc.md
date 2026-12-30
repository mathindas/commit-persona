# Desktop contract

The local main window invokes named commands. Data uses camelCase JSON. The Rust model and TypeScript interfaces define exact shapes.

| Operation | Input | Result |
| --- | --- | --- |
| Load | None | Validated library or recovery error |
| Add folder | Native picker | Updated library or cancellation |
| Save or remove profile | Validated profile or ID and references | Updated library |
| Forget repository | Registered ID | Updated library |
| Refresh | Progress channel | Tool status, individual repository outcomes and elapsed time |
| Preview | Repository and profile IDs, remote selection and push opt-in | Opaque ticket, current and proposed fields, sanitized destinations |
| Apply | Ticket | Fresh inspection and per-field results, or stale preview error |

Only the backend selects paths, Git keys, commands and executable locations. No raw process output, credential values or helper commands cross this boundary. The UI ignores events superseded by newer mutations.
