# code-monitor

A live terminal dashboard of the lines of code in a project, in the
spirit of [cloc](https://github.com/AlDanial/cloc), that updates itself
while you edit.

```sh
make install        # installs the `cm` command into ~/.local/bin
cm [PATH]
```

Or run it without installing: `make run ARGS=[PATH]`.

`PATH` defaults to the current directory. Files ignored by `.gitignore`,
hidden files and binary files are skipped.

## What it shows

- **Summary cards**: files, code, comment, blank and total lines, plus
  how much code changed since the monitor started
- **Composition bar**: each language's share of the code
- **Languages table**: cloc's columns, a session delta and a share bar;
  press Enter to see the files of a language
- **Activity**: files added (`+`), modified (`~`) or removed (`-`), with
  the change in code lines; rows touched in the last few seconds are
  highlighted in the table

Lines are classified like cloc does: a line with both code and a comment
counts as code, and comment markers inside string literals are ignored.

## Keys

| Key | Action |
|---|---|
| `Tab` / `Shift-Tab` | Move focus between the table and Activity |
| `↑` `↓` / `j` `k` | Move in the focused panel |
| `PgUp` `PgDn`, `g` `G` | Jump |
| `Enter` / `l` | Show the files of a language; in Activity, jump to the changed file |
| `Esc` / `h` | Back to languages; in Activity, return focus to the table |
| `s` | Next sort column |
| `S` | Reverse the sort |
| `r` | Rescan now |
| `x` | Reset the session: clear the activity log and count deltas from now |
| `Ctrl-Z` | Suspend to the shell; resume with `fg` |
| `q` / `Ctrl-C` | Quit |

## Development

| Command | Action |
|---|---|
| `make check` | Format check, clippy and tests; must pass before every commit |
| `make fmt` | Format the code |
| `make build` / `make release` | Debug or release build |
| `make install` | Install the `cm` command into `~/.local/bin` (override with `PREFIX=` or `BINDIR=`) |
| `make uninstall` | Remove the installed `cm` |
| `make clean` | Remove build output |

## License

[MIT](LICENSE)
