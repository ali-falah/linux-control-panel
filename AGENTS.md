# Project Rules — Linux Control Panel

Adapted from [CODE-INSTRUCTIONS.txt](CODE-INSTRUCTIONS.txt). Follow these rules on every task in this repository.

## 1. Single Source of Truth (Reuse First)
- Before writing any code, search the codebase for existing UI components, CSS classes/design tokens, utilities, validators, constants, types, error strings, and argv/command shapes.
- Reuse what exists (`src/lib/components/ui/`, `src/lib/utils/`, `src-tauri/src/utils/root_policy.rs`, `src-tauri/src/utils/privilege.rs`, etc.). Extend minimally if it almost fits; do not duplicate.
- Never define the same constant, validator, CSS class, or helper in two places.

## 2. Surgical Changes & Simplicity
- Make the minimum code change needed for the request; avoid speculative features, unused abstractions, and unrelated refactors.
- Match existing style and conventions.
- Remove imports/variables/functions orphaned by your own changes, but leave pre-existing dead code alone (mention it instead).
- State assumptions explicitly and ask when requirements are ambiguous.

## 3. Build & Verification Policy
- Do **not** run full production builds (`npm run build`) unless the user explicitly asks.
- Verify with targeted checks/tests instead (e.g. `npm run check`, `npm test`, `cargo check`, `cargo test`, or active dev server HMR).

## 4. Report Unrelated Bugs — Do Not Fix Silently
- When you notice bugs outside the current task (broken CSS classes, missing store members, dead code, inconsistent component usage, Svelte warnings, etc.), do **not** silently fix them or expand scope.
- Report each one with:
  - Location (`file:line`)
  - Root cause (not just the symptom)
  - One-line proposed fix
- Wait for the user to decide what to fix.

## 5. Safety & Communication
- Always code with system safety in mind — this app manages privileged Linux operations through `lcp-admin` and PolicyKit.
- Keep responses concise (short summaries, avoid long messages).
