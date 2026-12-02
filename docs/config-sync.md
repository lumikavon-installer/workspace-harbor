# Configuration synchronization

Workspace Harbor retains its `workspace-harbor/config` registration and existing
whole-configuration callback at `/sync/config`. Configuration revisions,
timestamps, validation, backups and native refresh continue to use the Store.

The AI Config Manager section in Settings shows registration, manager errors,
the last synchronization, participation and automatic participation. **Sync now**
runs the manager's application-scoped operation. Automatic participation changes
only this application's setting; the manager owns the schedule. Disabled
registrations remain disabled when the app starts again.

The status bar checks the manager periodically and links to Settings. Its running,
error and last-sync information comes from the manager's overall status; it does
not establish that this application was included in the last completed run.

If a callback changes settings while an editor draft is dirty, the draft is
retained and saving pauses until the user reloads it. Manager unavailability is
shown in the synchronization panel and does not prevent local editing.

Verification: `cargo test --manifest-path src-tauri/Cargo.toml config_sync --lib`,
`npm test`, and `npm run build`. The native tests use temporary files and synthetic
manager sockets; they do not contact a running manager.
