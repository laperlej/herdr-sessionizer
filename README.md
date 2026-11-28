# herdr-sessionizer

![showcase](https://github.com/user-attachments/assets/a7e8a39e-541c-4e9b-b15a-2aa8211884f8)

This plugin is based on ThePrimeagen's tmux sessionizer [script](https://github.com/ThePrimeagen/.dotfiles/blob/master/bin/.local/scripts/tmux-sessionizer), and is the [herdr](https://herdr.dev) version of [zellij-sessionizer](https://github.com/laperlej/zellij-sessionizer).

The idea is to provide a list of directories that contain your projects/repos. When open, the plugin will display a list of all the subdirectories (1 deep) for selection.

When a directory is selected, a new workspace will be created with its name and cwd set to the directory.

If the workspace already exists, it will focus it instead.

The search is done over a single combined flat list, so there is no need to navigate the file system.

Folders that already have a workspace show the state of its agents, using the same dots as herdr's sidebar: working, blocked, done or idle.

## Usage

- up/down arrow and shift+tab/tab: select previous/next folder
- enter: open the selected folder
- other characters will populate a search bar that will apply fuzzy find
- backspace deletes a character, ctrl+w deletes a word
- esc or ctrl+d: close

Additionally, there are a few Vim-like keybindings:

- ctrl+p/ctrl+n: select previous/next folder
- page up/page down: move the selection half a page up/down the folder list

## Installation

```bash
herdr plugin install laperlej/herdr-sessionizer
```

The install downloads the prebuilt binary for your platform (Linux or macOS, x86_64 or arm64). When there is none, it builds the plugin with `cargo`, which needs [Rust](https://rustup.rs).

## Configuration

Add the plugin to a keybinding in `~/.config/herdr/config.toml`.

In this example, the keybinding is bound to `f` in prefix mode:

```toml
[[keys.command]]
key = "prefix+f"
type = "plugin_action"
command = "herdr-sessionizer.open"
description = "sessionizer"
```

Then run `herdr server reload-config`.

The plugin reads its own `config.toml`, in the folder printed by:

```bash
herdr plugin config-dir herdr-sessionizer
```

```toml
root_dirs = ["~/projects", "~/workspaces"]
individual_dirs = ["~/.dotfiles", "/etc/nginx"]
```

arguments:

- root_dirs: list of paths, default is `["~"]`. Each path is scanned for subdirectories (1 level deep) which are then presented as selectable workspaces.
- individual_dirs: list of paths, default is `[]`. Each path is added directly as a selectable workspace, without scanning for subdirectories. This is useful for including specific directories that aren't grouped under a common parent.
- layout: name of the layout to use for new workspaces, see below. Without it, a new workspace is a single shell.
- folder_layouts: `true` to let a `.herdr-layout.toml` in the selected folder choose the layout, default is `false`.

### Layouts

A layout lists the tabs of a new workspace and how each tab is split:

```toml
layout = "dev"

[[layouts.dev.tabs]]
label = "code"
root = { split = "right", ratio = 0.6, first = { command = "nvim ." }, second = { label = "agent", command = "claude" } }

[[layouts.dev.tabs]]
label = "shell"
```

- A tab without `root` is a single shell.
- A split has `split = "right"` or `"down"`, an optional `ratio` (default `0.5`), and the two panes or splits it contains as `first` and `second`. Splits nest.
- A pane can have a `label`, a `cwd` (relative to the selected folder), a `command`, and `env`. A `command` is either a string run with `sh -c` or a list of arguments. When the command exits, the pane closes; end it with `; exec $SHELL` to keep a shell.

With `folder_layouts = true`, a `.herdr-layout.toml` in the selected folder replaces the configured layout for that folder. It holds the `[[tabs]]` of one layout:

```toml
[[tabs]]
label = "server"
root = { command = "npm run dev" }
```

**IMPORTANT:** a folder layout runs its commands as soon as you open the folder. Only turn `folder_layouts` on if you trust every folder under your `root_dirs`.

## Known limitations

- herdr moves every attached client when a plugin switches workspaces. With two clients attached to the same session, both switch to the folder you picked.

## Contributing

Contributions are welcome. Please open an issue or a pull request.

To work on the plugin, build it and link your checkout:

```bash
HERDR_SESSIONIZER_BUILD=source sh scripts/install.sh
herdr plugin link "$PWD"
```

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.
