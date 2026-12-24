# OpenCode configuration update (2026-12-24)

Requested changes applied to `~/.config/opencode/opencode.json` and `~/.config/opencode/agents/`:

1. **Static model catalogs removed** from every provider:
   - deleted the `models` maps for `refuseless`, `oneprovider`, `openrouter`, `gate`,
     `opencode`, `vercel`, `hetzner`, `local` (and removed the now-empty `opencode` and
     `openrouter` override entries);
   - models now come from the live models.dev/OpenCode catalog and provider discovery.
2. **Custom providers configured for live discovery** (V2 schema):
   - `refuseless`: migrated legacy `npm`/`options` to `package`/`settings` and added
     `"discovery": {"format": "openai"}`;
   - `oneprovider`, `gate`, `vercel`, `local`: added `"discovery": {"format": "openai"}`;
   - `hetzner`: static models removed; catalog models remain (expired token ignored per
     user instruction);
   - `anthropic` settings preserved.
3. **Model-pinning subagent configs removed**:
   - deleted all 31 `*.md` files in `~/.config/opencode/agents/` (each only wrapped a
     specific model);
   - removed the top-level `agents` map (`title` pinned `opencode-go/iceman-contributor-free`);
   - backups: `agents.bak-20261224-002510-pre-model-refresh/`,
     `opencode.json.bak-20261224-002510-pre-model-refresh`.
4. **Reloaded** with `opencode reload`.

## Verification (live)

- `opencode debug agents`: only built-in agents remain (`build`, `plan`, `compaction`, ...).
- `opencode models`: **1,377 models** available.
- Provider counts after reload:
  - `opencode-go`: 28 (includes `muse-ember-1.1` and `deepseek-v4.1-flash`)
  - `opencode`: 5 (includes `deepseek-v4.1-flash-free`)
  - `openrouter`: 347
  - `vercel`: 443
  - `oneprovider`: 89
  - `gate`: 389
  - `refuseless`: 14
  - `hetzner`: 4 (catalog; token expired, ignored)
  - `local`: 0 while the local llama.cpp server is offline; discovery populates when it runs
  - built-in/catalog providers: `anthropic` 19, `openai` 18, `mistral` 18, `github-copilot` 1,
    `console-deepseek` 2.
- Subagents for this task were launched through built-in `general` with explicit model
  `opencode-go/deepseek-v4.1-flash` (runtime/frontend/backend) and
  `opencode-go/muse-ember-1.1` (tooling). `muse-spark` is NOT used.
