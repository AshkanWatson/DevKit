# Catalog and artifact flow

```mermaid
sequenceDiagram
    participant U as User
    participant F as Flutter
    participant R as Rust Core
    participant A as Catalog API
    participant S as Official Artifact Source
    U->>F: Select package and version
    F->>R: Request install plan
    R->>A: Fetch manifest (or use cache)
    A-->>R: Validated package metadata
    R->>R: Resolve version and dependencies
    R-->>F: Preview plan for confirmation
    U->>F: Confirm
    F->>R: Start install job
    R->>S: Download declared artifact
    S-->>R: Artifact bytes
    R->>R: Verify hash/signature and safe extraction
    R->>R: Install via typed adapter
    R->>R: Validate and register version
    R-->>F: Job events and completion
```

The API supplies metadata, not executable instructions. The client downloads the artifact from the source declared in the validated manifest. All installation behavior is implemented in reviewed Rust adapters.
