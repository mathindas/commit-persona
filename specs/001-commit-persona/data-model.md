# Data model

Version 1 stores profiles and registrations in a per-user JSON document. IDs are unique within a collection. Profile labels are unique and nonempty. A commit name and email exclude controls and angle brackets. An optional preference has a transport, source host, optional port and a username or SSH alias. For SSH a previously set alias can remain the target on refresh.

A registration has a canonical working tree path, an optional profile ID, a chosen remote and an opt-in for push. Removing a profile clears references after confirmation. Removing a registration never unsets Git values.

A live snapshot contains separate author and committer, config source, branch and default remote, shared scope, sanitized fetch and push destinations and warnings. Endpoints keep syntax, host, port, user and path distinct. Discovery results belong only to the exact service queried. Neither snapshots nor discovery are saved.

A preview binds a registration and profile to observed inputs and proposed fields in memory. Apply consumes that preview, validates the inputs and checks the result. Stale plans need a new preview. Failures report which changes remain and which were restored.
