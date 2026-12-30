---
name: qwota
description: Check the current coding agent's subscription quota with qwota and decide when to pause. Use when asked about remaining quota or when asked to budget a long task or stop before hitting a subscription limit.
---

# Quota checkpoints

Use the provider for the agent running this task. Run one of:

- Codex: `qwota agent codex`
- Antigravity: `qwota agent antigravity`
- Claude Code: `qwota agent claude`

Read the single JSON object's `decision` even when the command exits nonzero. Use `--reserve N` if the user specifies a percentage to keep in reserve. The default is 10%. For Antigravity, if you know the current model's exact quota group, pass `--group "NAME"` to ignore unrelated model groups. A probe without `--group` considers all reported windows for the provider.

For quota-aware long tasks, check before starting and between substantial batches of work.

- `continue` (0). Proceed with the next batch.
- `pause` (10). Finish the smallest safe checkpoint, record what remains, and yield without starting another batch.
- `stop` (11). Yield at the first safe point. Report the limiting window and its available reset time.
- `unknown` (12). Report that the quota could not be determined. If the task is conditioned on a known quota, checkpoint and yield. Include the probe's `error` if present.

`resets_at` is a Unix timestamp in seconds. Claude Code uses the latest local status-line snapshot. If it is unavailable, the user can check `/usage` in Claude Code.
