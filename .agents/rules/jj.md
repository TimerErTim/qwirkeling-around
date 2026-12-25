---
trigger: always_on
description: Local Jujutsu (jj) version control workflow rule
---

# Local Version Control Rules (jj)

- Always use `jj` (Jujutsu) for commits and version control operations, never raw `git commit`.
- Check `jj status` and `jj diff` before committing.
- Use `jj commit -m "<conventional message>"` with real newlines.
