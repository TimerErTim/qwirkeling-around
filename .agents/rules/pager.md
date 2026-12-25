---
trigger: always_on
description: Disable interactive pagers for CLI commands
---

# Pager Rule

- Always set `PAGER=cat` and `GH_PAGER=cat` on CLI commands that may paginate output.
