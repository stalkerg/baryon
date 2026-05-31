# Agent Guidelines

## Governing Principles

This project is guided by three engineering principles, in this order:

1. **KISS** — Keep It Simple, Stupid.
2. **YAGNI** — You Aren't Gonna Need It.
3. **DRY** — Don't Repeat Yourself.

These principles are not slogans. They define how every implementation decision should be made.

## KISS — Keep It Simple, Stupid

Prefer the simplest correct solution that fully solves the current problem.

### What this means here

- Choose boring, understandable Rust over clever abstractions.
- Keep data flow explicit.
- Keep modules small and focused.
- Prefer clear types and clear function names over comments explaining confusing code.
- Prefer straightforward control flow over macro-heavy or trait-heavy designs.
- Make state transitions easy to trace.
- Keep UI components focused on rendering and user interaction.
- Keep business logic out of GPUI views.
- Avoid hidden global state unless there is a very strong reason.

### What to avoid

- Over-engineered frameworks inside the app.
- Generic abstractions before there are multiple proven use cases.
- Deep inheritance-like trait hierarchies.
- Hard-to-debug async flows.
- Clever code that only the author understands.
- Mixing storage, security, sync, and UI logic in the same place.

### Decision rule

If two solutions are both correct, choose the one that is easier to read, test, debug, and delete.

## YAGNI — You Aren't Gonna Need It

Do not build features, extension points, abstractions, or configuration that are not needed for the current milestone.

### What this means here

- Build the native GPUI authenticator step by step.
- First solve the local-only authenticator correctly.
- Do not build Proton Sync infrastructure until the local storage/security model is solid.
- Do not add plugin systems, theme engines, or provider abstractions before they are needed.
- Do not design for hypothetical UI frameworks. GPUI is the chosen UI stack.
- Do not add compatibility layers for web/Tauri/React.
- Do not add premature caching, background workers, or queues unless the current code needs them.

### What to avoid

- "We might need this later" code.
- Large abstractions with only one implementation.
- Configuration flags for behavior that is not used.
- Placeholder systems that pretend to be architecture.
- Stubbed features that look real but do nothing useful.

### Decision rule

If the current milestone does not require it, do not build it. Leave a concise note if the future need is important, but keep it out of the implementation.

## DRY — Don't Repeat Yourself

Avoid duplicated knowledge, duplicated logic, and duplicated security-sensitive behavior.

### What this means here

- Reuse the existing `proton-authenticator` Rust core for TOTP, Steam, import/export, QR, ordering, and sync operation logic.
- Centralize encryption/decryption helpers.
- Centralize storage key handling.
- Centralize error mapping.
- Centralize domain model conversions.
- Keep database schema knowledge in the storage layer.
- Keep UI formatting helpers reusable but not over-generalized.
- Prefer one tested implementation over several almost-identical copies.

### What to avoid

- Copying TOTP generation logic into the app.
- Reimplementing parsers already available in the Rust core.
- Repeating SQL fragments across unrelated modules.
- Duplicating encryption tags or key derivation logic.
- Duplicating GPUI components for tiny visual differences.
- Divergent error messages for the same failure mode.

### Decision rule

If a rule or behavior must stay consistent, it should live in one place and have tests.

## Testing Expectations

Cover as much meaningful code as possible with tests.

Testing is especially important because this app handles secrets, local encryption, imports, exports, and future sync behavior.

### Code that should be tested aggressively

- Storage key generation and loading.
- Key rotation.
- AES-GCM encryption/decryption helpers.
- Password lock and offline verifier logic.
- SQLite migrations.
- Item repository operations.
- Domain model conversions.
- Import/export round trips.
- Backup naming and pruning.
- Error handling for corrupted or missing data.
- Sync operation mapping and application logic.
- Any code that touches secrets.

### Testing style

- Prefer fast unit tests for pure logic.
- Use temporary SQLite databases for storage integration tests.
- Use fake keyring/network adapters for deterministic tests.
- Test failure paths, not only happy paths.
- Add regression tests for every bug fix.
- Keep tests clear and readable; test code should follow KISS too.

### Minimum rule

New non-trivial logic should come with tests unless there is a clear reason it cannot be tested directly. If direct testing is hard, refactor the code until the core logic is testable.

## No Hacks or Half-Solutions

Avoid hacks, temporary patches, and partial solutions whose only purpose is to close the task and report success.

This project should be built cleanly. A task is not truly done if the implementation is fragile, misleading, insecure, or impossible to maintain.

### Not acceptable

- Hardcoded secrets or paths.
- Fake implementations presented as complete.
- Silent error swallowing in important flows.
- Security TODOs in code paths that already handle real user data.
- UI that claims an action succeeded when it did not.
- Database migrations that can destroy data without recovery.
- Fallback behavior that weakens security without explicit user awareness.
- Copy-pasted code with small edits instead of a shared implementation.
- Commenting out failing logic to make tests pass.
- Disabling tests to finish faster.

### Acceptable temporary work

Temporary work is acceptable only when it is explicit, safe, and does not pretend to be complete.

If something is intentionally incomplete:

- mark it clearly;
- keep it away from security-sensitive production paths;
- document what remains;
- prefer making the feature unavailable over shipping a misleading partial implementation.

## When to Stop and Ask

If a clean, correct, and maintainable solution is not obvious, stop and ask the user.

Ask questions instead of forcing a hack.

### Stop and ask when

- The clean solution requires a product decision.
- There are multiple valid architecture choices with real tradeoffs.
- A requirement conflicts with security or data safety.
- The implementation would need a hack to appear complete.
- The task requires behavior that is not specified.
- You cannot preserve user data safely.
- You cannot test the important behavior without changing the design.
- A dependency choice has long-term consequences.
- You are tempted to add a workaround just to finish the task.

### How to ask

- Explain the blocking issue briefly.
- Give the clean options.
- Recommend one option when possible.
- Wait for user direction before implementing a compromise.

## Definition of Done

A task is done only when:

- the implementation is simple and understandable;
- the current requirement is solved without unnecessary future features;
- duplicated logic was avoided or intentionally justified;
- meaningful tests were added or updated;
- important failure paths were considered;
- no hack or fake completion was introduced;
- formatting/lint expectations are satisfied where available;
- the result can be explained honestly to the user.

## Project Direction Reminder

This is a native Rust + GPUI Linux application.

Do not introduce web technologies, Tauri compatibility layers, browser storage, JavaScript runtime dependencies, or WebView-based UI. Existing web/Tauri code may be used as behavior reference only; the implementation should be native and clean from the start.
