# lazyai

A terminal UI for managing AI coding sessions per project, in the spirit of [lazygit](https://github.com/jesseduffield/lazygit) and [lazydocker](https://github.com/jesseduffield/lazydocker).

Today lazyai runs [Claude Code](https://code.claude.com). The architecture lets other providers be added; see [Adding a provider](#adding-a-provider).

```
┌ Projects ───────────────┐┌ Session · lazyai · refactor keymap ─────────────────────┐
│ ⠋ lazyai                ││                                                         │
│ ? api-gateway           ││  > add an attention filter to the projects pane         │
│ ✓ dotfiles              ││                                                         │
│ ○ blog                  ││  ● I'll add a `ToggleAttentionFilter` action ...        │
└─────────────────────────┘│                                                         │
┌ Sessions ───────────────┐│                                                         │
│ ▶ refactor keymap       ││                                                         │
│   fix notifications     ││                                                         │
│   initial scaffold      │├ Terminal · ~/code/lazyai ───────────────────────────────┤
│                         ││ $ cargo test --workspace                                │
└─────────────────────────┘└─────────────────────────────────────────────────────────┘
```

## Features

- **Git branch** of each project next to its name, refreshed every two seconds.
- **Add a project without typing its path** (`a`): the folders where you ran Claude Code lately, then [zoxide](https://github.com/ajeetdsouza/zoxide)'s, newest first. Type words to search, `ctrl+j` / `ctrl+k` to pick, `enter` to add. Text that starts with `/`, `~` or `.` is a path with `tab` completion.
- **Projects** with live agent status. Each project shows the status of its sessions:

  | Icon | Status |
  |---|---|
  | `⠋` | in progress |
  | `✓` | done |
  | `○` | idle |
  | `?` | needs your input |

  Press `f` to toggle the attention filter, which shows only projects that are done or need input.
- **Sessions:** list, resume, create, close and delete Claude Code sessions of the selected project. Running sessions keep working in the background while you switch between them.
- **Embedded Claude Code.** Claude runs in a real pseudo terminal inside the right pane, so every Claude feature works, including slash commands, permission prompts and `/voice` dictation.
- **Normal mode** (`ctrl+space`), for reading and copying the transcript like in vim:
  - motions and scrolling;
  - visual selection: `v`, `V`, `ctrl+v`;
  - text objects: `yiq` (inside any quotes), `yi"`, `yib`, `yic` (a whole code block from the answer), `yip` and more;
  - search with `/` `?` `n` `N`;
  - **jump** `s`, like flash.nvim: type a few letters, matches on screen get labels, press a label to move there (in visual mode the selection follows);
  - **hint mode** `f`: labels over paths, URLs, hashes and `file:line`; type a label to copy;
  - **quote** `>`: sends the selection to Claude's prompt as a `> quote`, so you can answer it.
- **Project terminal** (`ctrl+/`): a shell in the project directory opens at the bottom. `ctrl+/` hides it and the shell keeps running, background jobs included. `ctrl+d` ends it.
- **Editors:** open the project in nvim, VS Code or any configured editor (`e`). lazyai detects your terminal (tmux, kitty, WezTerm, Ghostty, iTerm2, Terminal.app, Alacritty) and opens terminal editors in a new tab or window. They can also run embedded inside lazyai.
- **Forge:** `o` opens the repository on GitHub or GitLab; `O` opens the merge or pull request of the current branch. It uses `gh` or `glab` when installed and URLs otherwise.
- **Remote control** (`r`): turns [Remote Control](https://code.claude.com/docs/en/remote-control) on or off for the running session. To enable it for every new session, set it in the config.
- **Desktop notifications** when a session finishes or asks a question while lazyai is in the background or the session is not on screen.
- **Keyboard layout** (`[keyboard_layout]`, off by default): English while keys are commands, your own layout while you type to the AI.
- **Keys in other layouts** (`[layout_keys.<name>]`, Russian – PC built in): keys of another layout act as the Latin keys at the same places in normal mode and with ctrl or alt, so `ы` jumps and `ctrl+/` opens the terminal without switching the layout.
- **Every key is configurable.**

## Installation

### Homebrew (macOS, Linux)

```sh
brew install mrOwner/tap/lazyai
```

### Shell installer

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/mrOwner/lazyai/releases/latest/download/lazyai-installer.sh | sh
```

Prebuilt binaries are published on [GitHub Releases](https://github.com/mrOwner/lazyai/releases) for:
- macOS: arm64 and x86_64;
- Linux: arm64 and x86_64, glibc and musl.

### Cargo

```sh
cargo install lazyai --locked
```

### Nix

```sh
nix profile install github:mrOwner/lazyai
```

With home-manager:

```nix
{
  inputs.lazyai.url = "github:mrOwner/lazyai";

  # in your home-manager configuration:
  imports = [ inputs.lazyai.homeManagerModules.default ];
  programs.lazyai = {
    enable = true;
    settings = {
      sessions.remote_control_on_create = true;
      editor.default = "nvim";
    };
  };
}
```

An overlay is available as `lazyai.overlays.default`.

### From source

```sh
git clone https://github.com/mrOwner/lazyai && cd lazyai
cargo install --path crates/cli --locked
```

### Man page and shell completions

The Nix package installs the man page and shell completions automatically. With the other installation methods, generate them yourself:

```sh
lazyai man > ~/.local/share/man/man1/lazyai.1
lazyai completions zsh  > "${fpath[1]}/_lazyai"
lazyai completions fish > ~/.config/fish/completions/lazyai.fish
lazyai completions bash > ~/.local/share/bash-completion/completions/lazyai
```

## Requirements

- The [`claude`](https://code.claude.com) CLI in `PATH`, logged in.
- Remote Control and `/voice` need a claude.ai login (Pro, Max, Team or Enterprise). API keys, Bedrock and Vertex do not support them.
- On macOS, microphone access for `/voice` belongs to your terminal app. Grant it in System Settings → Privacy & Security → Microphone.
- Optional, each only for its feature. Without them lazyai still runs; the feature shows an error or falls back.

| Tool | Used for | Without it |
|---|---|---|
| `git` | `o` / `O`: open the repository or MR/PR in the browser | both keys report an error |
| `lazygit` | `ctrl+g`: the git UI of the project | the key reports an error |
| `gh` (GitHub) / `glab` (GitLab) | `O`: open the MR/PR of the current branch directly | `O` opens the MR/PR search for the branch |
| `nvim` | `e`: open the project in Neovim | the editor does not start |
| `code` | `e`: open the project in VS Code. In VS Code run "Shell Command: Install 'code' command in PATH" | the editor does not start |
| `zoxide` | `a`: recent directories you `cd`'d into, after the ones from Claude Code | only Claude Code folders are offered |
| `macism` (macOS) / `xkb-switch` (Linux, X11) | `[keyboard_layout]`: switch the keyboard layout | the layout is not switched; the error is shown once |

Terminal editors open in a new tab of the detected terminal: tmux, WezTerm, Ghostty, iTerm2 and Terminal.app need nothing more. kitty needs `allow_remote_control yes` in `kitty.conf`.

The clipboard, desktop notifications and the browser use the system and need no tools.

## Configuration

```sh
lazyai config init   # write the documented default config
lazyai config path   # print its location
lazyai config edit   # open it in $EDITOR
```

The config lives in `~/.config/lazyai/config.toml` (also on macOS). Every section is optional. [`config.example.toml`](config.example.toml) describes every field with its default; `lazyai config init` writes the same file.

```toml
[sessions]
remote_control_on_create = false   # start new sessions with --remote-control

[providers.claude]
command = "claude"
args = []

[notifications]
enabled = true
on_done = true
on_question = true

[terminal]
shell = "/bin/zsh"                 # defaults to $SHELL

[editor]
default = "nvim"

[editors.nvim]
command = ["nvim", "{path}"]
terminal = true
open_in = "tab"                    # tab | window | embedded

[editors.zed]
command = ["zed", "{path}"]

# Override how a detected terminal opens tabs and windows.
# Names: tmux, kitty, wezterm, ghostty, iterm, apple_terminal, alacritty, default.
[launchers.kitty]
tab = ["kitty", "@", "launch", "--type=tab", "--cwd={cwd}", "{cmd}"]
window = ["kitty", "@", "launch", "--type=os-window", "--cwd={cwd}", "{cmd}"]

[forge.hosts]
"gitlab.example.com" = "gitlab"
```

### Keys

Keys are grouped by context:

```toml
[keys.<context>]
action = "key"
other_action = ["key", "alternative"]
```

- A key is a character or a name: `enter`, `esc`, `tab`, `space`, `up`, `f1` and so on. It can have modifiers: `ctrl+space`, `alt+j`, `shift+tab`.
- Sequences are space separated: `"g g"`.
- Contexts:
  - `global`
  - `projects`
  - `sessions`
  - `session` (typing into Claude)
  - `normal`
  - `normal_object` (after an operator in normal mode)
  - `terminal`
  - `popup`

Default bindings:

**global**

| Key | Action |
|---|---|
| `h` / `l`, `tab` | switch between the projects and sessions lists (the session pane opens only with `enter` on a session) |
| `j` / `k` | move down / up |
| `g g`, `home` / `G`, `end` | first / last item |
| `1` / `2` / `3` | focus projects / sessions / session |
| `ctrl+l` | back to the session pane |
| `?` | help |
| `q` | quit |

**projects**

| Key | Action |
|---|---|
| `a` | add project |
| `d` | delete project |
| `r` | toggle remote control of the active session |
| `/` | search |
| `f` | attention filter (done / needs input only) |
| `e` | open in editor |
| `o` | open repository in browser |
| `O` | open merge / pull request |
| `ctrl+g` | open lazygit of the project full screen (`[git_ui]` in the config); quitting it returns to lazyai |
| `enter` | go to sessions |

**sessions**

| Key | Action |
|---|---|
| `enter` | open session |
| `a` | new session |
| `d` | delete session |
| `c` | close a running session (frees memory, keeps the transcript; `enter` resumes it) |
| `/` | search |

**session** (typing into Claude). All keys go to Claude except these:

| Key | Action |
|---|---|
| `ctrl+space` | normal mode |
| `ctrl+/` | toggle project terminal |
| `f1` | help |

**terminal** (typing into the shell). All keys go to the shell except these:

| Key | Action |
|---|---|
| `ctrl+space` | normal mode over the terminal output |
| `ctrl+/` | hide the terminal (the shell keeps running) |
| `f1` | help |

**normal**

| Key | Action |
|---|---|
| `h` `j` `k` `l` `w` `b` `e` `0` `^` `$` | motions |
| `g g` / `G` | top / bottom |
| `ctrl+u` / `ctrl+d` | half page up / down |
| `H` `M` `L` | top / middle / bottom of screen |
| `v` / `V` / `ctrl+v` | visual / line / block selection |
| `y`, `y y`, `Y` | yank selection / line / to end of line |
| `>` | quote the selection into the prompt of the pane |
| `/` `?` `n` `N` | search |
| `s` | jump: type text, then a label (`enter` = nearest match) |
| `f` | hint mode |
| `g x` | open the URL or path under the cursor (in visual mode: the selection) |
| `i` / `esc` / `ctrl+space` | back to typing |
| `ctrl+/` | toggle project terminal |
| `ctrl+h` / `q` | focus the lists |
| `f1` | help |

**normal_object**, after `y` or `>`:

| Key | Action |
|---|---|
| `i` / `a` | inner / around |
| `w` `W` | word / WORD |
| `q` | any quotes |
| `"` `'` `` ` `` | quotes |
| `(` `b` `[` `{` `<` | brackets |
| `p` | paragraph |
| `c` | code block |

**terminal**

| Key | Action |
|---|---|
| `ctrl+/` | hide (the shell keeps running) |
| `ctrl+d` | exit the shell |

Claude Code itself uses `ctrl+_` for undo, and many terminals send the same byte for `ctrl+/`. In lazyai, undo is still available as `ctrl+shift+-`.

## Adding a provider

Each provider is a set of trait implementations in `crates/infra/src/providers/<name>/`, plus one registration line in `crates/cli/src/wiring.rs`. See [CLAUDE.md](CLAUDE.md#adding-an-ai-provider) for the checklist.

## Development

```sh
nix develop                     # rustc, cargo, clippy, rustfmt, rust-analyzer, cargo-dist, release-plz
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p lazyai
```

The code is split into layers, one crate each: `domain` → `app` → `infra` / `tui` → `cli`. The rules are in [CLAUDE.md](CLAUDE.md).

### Releasing

1. [release-plz](https://release-plz.dev) opens a release PR on every push to `main`. Merging it publishes all crates to crates.io and pushes the `vX.Y.Z` tag.
2. The tag triggers [cargo-dist](https://opensource.axo.dev/cargo-dist/). It builds the binaries, creates the GitHub release with the shell installer, and updates the formula in [`mrOwner/homebrew-tap`](https://github.com/mrOwner/homebrew-tap).

Repository secrets:

| Secret | Purpose |
|---|---|
| `CARGO_REGISTRY_TOKEN` | crates.io token for publishing |
| `RELEASE_PLZ_TOKEN` | a GitHub token with `contents` and `pull-requests` write access. A token is needed because tags pushed with the default `GITHUB_TOKEN` do not trigger the release workflow |
| `HOMEBREW_TAP_TOKEN` | a GitHub token with write access to `mrOwner/homebrew-tap` (used by cargo-dist) |

## License

[MIT](LICENSE)
