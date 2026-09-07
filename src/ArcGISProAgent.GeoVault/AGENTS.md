# GeoVault maintenance rules

This directory is a trusted privacy boundary, not an ordinary data-formatting layer.

- Use synthetic fixtures only. Never ask for, search for, read, or print production keys, GIS data, mappings, DPAPI files, vault snapshots, or decrypted settings.
- Implement new operations as reviewed `IPrivacyOperationAdapter` classes. Do not add a raw-data fallback or a disable/bypass flag to requests, environment variables, UI, or MCP tools.
- Keep `ILocalKeyProvider`, `TokenVault.Resolve`, and `ProtectedLocalStore.Load` inside the trusted process. They are not MCP/IPC endpoints for agents.
- Preserve unknown-operation denial, exact input schemas, typed/parent-scoped handles, bounded outputs, output property allowlists, generic errors, and write-before-release behavior.
- Never introduce custom cryptography, hard-coded production keys, predictable tokens, or a plaintext key/vault fallback.
- Every adapter needs positive task tests plus negative leakage tests, malicious arguments, unknown fields, expired/wrong-scope handles, and utility-failure tests.
- Numeric accuracy/correlation checks are utility tests, not re-identification proofs. Coordinates, geometry, rasters, secrets, paths, and unclassified data stay local by default.
- Do not claim that DPAPI, `.gitignore`, prompts, or application code isolate a same-user or administrator agent. Production deployment needs an independently enforced OS/VM boundary.
- Preserve the user's local feature work. Port the small dispatcher boundary into their existing code; do not replace their application with the GitHub reference version.
- Run `scripts/Test-GeoVault.ps1` after changes. Windows DPAPI and ArcGIS SDK smoke tests must be reported separately from cross-platform core tests.
- Development/agent edits end before production provisioning. Production code changes need human review and a new trusted build before secret access resumes.
