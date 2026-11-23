# Arcnave harness (Rust)

The agent harness the desktop app runs. Since 2026-11-22 this folder is the only copy: the Rust source, and the files
the harness reads at run time. The Python harness it was ported from is gone (owner: "python harness vendam, rust is
default"); its history is in git and in the GitHub repos `arc-harness` (Rust, up to 2026-11-20) and this repo.

## What is here

| Path | What |
|------|------|
| `src/`, `Cargo.toml`, `Cargo.lock`, `build.sh` | Rust source and build script |
| `tests/fixtures/`, `tools/phase2b_setup.json` | Fixed inputs/outputs the differential tests compare against (made from the Python harness before it was removed) |
| `ui/` | The harness's own web app (`serve` → `GET /`; the desktop app copies it to `tools/arc-harness/ui` for `"ui": "new"`) |
| `config.desktop.yaml` | The desktop app's config (`ARCNAVE_CONFIG`) |
| `skills/` | Skills the harness loads (`skills_dir` = `ARCNAVE_ROOT/skills`) |
| `harness/tools/` | Helper scripts the Rust tools run in their own Python venvs: `page_probe.py`, `picture_probe.py` (Playwright), `manim_run.py`, `manim_guard.py`, and `widget_kit_head.html` |
| `harness/netguard.py` | Address policy `page_probe.py` loads by path |
| `scripts/picture_stop_hook.py` | Stop hook named in `config.desktop.yaml` |
| `bench/` | Terminal-Bench adapter files |
| `data/` | Run data for command-line runs (the app keeps its own data under `D:\arcnave\data\harness`) |
| `BUGS.md` | Python bugs and loopholes found while porting, and how the port handles them |

The desktop app (`apps/desktop/local.cjs`) starts `tools/arc-harness/arc-harness.exe serve` with
`ARCNAVE_ROOT=D:\arcnave\harness` and `ARCNAVE_CONFIG=D:\arcnave\harness\config.desktop.yaml`.

## Build, test, ship (Git Bash)

```bash
cd /d/arcnave/harness
./build.sh test
./build.sh build --release
cp target/release/arc-harness.exe ../tools/arc-harness/arc-harness.exe   # app closed first; restart the app after
```

`build.sh` puts the Rust GNU toolchain's tools on PATH and uses LLVM's `llvm-ar` (rustup component `llvm-tools`) as
`dlltool`; the bundled mingw dlltool cannot run here because there is no assembler. Only pure-Rust crates are used
(no C compiler on this laptop); TLS goes through Windows' own schannel (native-tls).

## Try it

```bash
export ARCNAVE_ROOT='D:\arcnave\harness'
target/release/arc-harness.exe health 'D:\arcnave\harness\config.desktop.yaml'
target/release/arc-harness.exe ask 'D:\arcnave\harness\config.desktop.yaml' -- "what is photosynthesis?"
target/release/arc-harness.exe sandbox 'D:\arcnave\harness\config.desktop.yaml' -- 'python3 -c "print(2+2)"'
ARCNAVE_PORT=47911 target/release/arc-harness.exe serve 'D:\arcnave\harness\config.desktop.yaml'
```

Use another port than 47900 while the app runs. `ask` sends one real request to the configured model.

## Notes

- Budget / context fixes A1-A24 (Anthropic-sourced) run only with `fixes.budget_context_fixes: true`; their prompt
  texts are the `bcf:<name>` keys in `src/py_prompts.json`. Tests: `src/context/tests_bcf.rs`,
  `src/orchestrator/tests_bcf.rs`.
- `src/py_prompts.json` and `tests/fixtures/*.json` were generated from the Python harness. With it removed they are
  edited by hand from now on; the generator scripts were not kept.
- Not ported: the bwrap backend's allowlist network proxy for the Linux side (see `src/sandbox.rs`).
