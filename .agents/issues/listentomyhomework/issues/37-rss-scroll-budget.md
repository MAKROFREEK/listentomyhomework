# 37: memory and scroll performance budget

Type: task

**What to build:** Hold the steady-state memory and scroll frame budgets.

**Blocked by:** 18 (reading view and paragraph browse cursor)

**Status:** ready-for-agent

- [ ] Steady-state RSS stays under 1.5 GB with the model loaded.
- [ ] Scroll and zoom hold 60 fps on a representative large document.
- [ ] The measurement conditions and numbers are recorded.
