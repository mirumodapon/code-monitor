# code-monitor

Read the relevant guideline before working:

- Comments: docs/guidelines/COMMENT.md
- Directories and worktrees: docs/guidelines/DIRECTORY_STRUCT.md
- Branches and commits: docs/guidelines/GIT_COMMIT.md

Source: https://github.com/mirumodapon/llm-prompt

## Full check

Every commit must pass `make check`, which runs:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```
