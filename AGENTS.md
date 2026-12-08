## Agent skills

### Issue tracker

Issues live as GitHub issues in `MAKROFREEK/listentomyhomework` (use `gh`). Legacy local tickets in `.agents/issues/` are archived read-only. See `.agents/issue-tracker.md`.

### Triage labels

Five canonical roles, default label strings. See `.agents/triage-labels.md`.

### Domain docs

Single-context: `.agents/glossary.md` + `.agents/adr/`; other docs in `.agents/docs/`. See `.agents/domain.md`.

### Testing and remote access

- Never request or take remote control of the user's computer, desktop, screen, keyboard, mouse, or session.
- Screenshots are permitted only of the application or tool window under test. Never capture the wider desktop, other windows, or unrelated content.
- Do not drive the user's GUI, audio device, or other interactive hardware to complete a test.
- If a check needs a human, stop and tell the user exactly what to run and what to record. Do not claim the check passed.
- Run only local automated tests, builds, and benchmarks that do not take control of the user's machine.


### Git safety

- Never run destructive git commands on a tree with uncommitted work: no `git reset --hard`, no `git checkout .`, no `git clean`, and no branch switch that would drop changes. Stash first if a switch is unavoidable.
- Sync a stale branch with `git fetch` then `git rebase origin/main` (or `git merge --ff-only origin/main`). Both refuse to run on a dirty tree instead of discarding edits. Never sync with `git reset --hard`.
- If a local edit is lost anyway, check the user's backup copies before declaring it unrecoverable, and say plainly what was lost.
