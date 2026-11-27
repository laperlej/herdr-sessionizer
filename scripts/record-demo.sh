#!/bin/sh
# Records the README showcase video with tui-test (https://github.com/microsoft/tui-test).
#
# Everything runs in a throwaway HOME with its own herdr server, so the recording never
# shows your real workspaces, hostname or shell prompt, and never touches your session.
#
#   sh scripts/record-demo.sh [output.gif|output.mp4]
#
# The extension picks the format; mp4 needs ffmpeg on PATH, gif does not.
set -eu

ROOT=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
OUT=$(realpath -m "${1:-$ROOT/showcase.gif}")
FORMAT=${OUT##*.}
DEMO=$(mktemp -d)
SESSION="herdr-sessionizer-demo-$$"
SOCKET="$DEMO/.config/herdr/herdr.sock"

herdr_env() {
    env -u HERDR_SOCKET_PATH -u HERDR_PANE_ID -u HERDR_TAB_ID -u HERDR_WORKSPACE_ID \
        -u HERDR_ENV -u HERDR_SESSION -u HERDR_BIN_PATH \
        HOME="$DEMO" XDG_CONFIG_HOME="$DEMO/.config" XDG_DATA_HOME="$DEMO/.local/share" \
        XDG_STATE_HOME="$DEMO/.local/state" ZDOTDIR="$DEMO" TERM=xterm-256color "$@"
}
h() { herdr_env HERDR_SOCKET_PATH="$SOCKET" herdr "$@"; }
tt() { tui-test --session "$SESSION" "$@"; }
pause() { sleep "${1:-0.8}"; }
slowly() { # text
    printf '%s' "$1" | fold -w1 | while IFS= read -r c; do
        tt type "$c" >/dev/null
        sleep 0.12
    done
}

cleanup() {
    tt close >/dev/null 2>&1 || true
    h server stop >/dev/null 2>&1 || true
    rm -rf "$DEMO"
}
trap cleanup EXIT

mkdir -p "$DEMO/.config/herdr"
for dir in projects/api projects/blog projects/dotfiles projects/herdr-sessionizer \
    projects/herdr-choose-tree projects/web-app projects/notes work/billing work/infra; do
    mkdir -p "$DEMO/$dir"
done
printf 'PS1="%%F{blue}%%1~%%f %%# "\n' > "$DEMO/.zshrc"
cat > "$DEMO/.config/herdr/config.toml" <<'EOF'
onboarding = false

[ui]
window_title = "herdr: {workspace}"

[[keys.command]]
key = "prefix+f"
type = "plugin_action"
command = "herdr-sessionizer.open"
EOF

herdr_env herdr server >/dev/null 2>&1 &
for _ in 1 2 3 4 5 6 7 8 9 10; do [ -S "$SOCKET" ] && break; pause 0.5; done
h plugin link "$ROOT" >/dev/null
cat > "$(h plugin config-dir herdr-sessionizer)/config.toml" <<'EOF'
root_dirs = ["~/projects", "~/work"]
layout = "dev"

[[layouts.dev.tabs]]
label = "code"
root = { split = "right", ratio = 0.6, first = { label = "editor" }, second = { label = "agent" } }

[[layouts.dev.tabs]]
label = "shell"
EOF

workspace() { # label -> root pane id
    h workspace create --cwd "$DEMO/projects/$1" --label "$1" |
        sed -n 's/.*"root_pane":{[^}]*"pane_id":"\([^"]*\)".*/\1/p'
}
workspace notes >/dev/null
api=$(workspace api)
blog=$(workspace blog)
h pane report-agent "$api" --source demo --agent claude --state working >/dev/null
h pane report-agent "$blog" --source demo --agent claude --state blocked >/dev/null
h workspace focus "$(h workspace list | sed -n 's/.*"workspace_id":"\([^"]*\)","[^}]*"label":"notes".*/\1/p' | head -n 1)" >/dev/null 2>&1 || true

tt run --config "$ROOT/scripts/demo-tui-test.toml" --cols 110 --rows 30 \
    --env TERM=xterm-256color --no-wait-ready \
    sh -c "$(command -v env) -u HERDR_SOCKET_PATH -u HERDR_PANE_ID -u HERDR_TAB_ID -u HERDR_WORKSPACE_ID -u HERDR_ENV HOME='$DEMO' XDG_CONFIG_HOME='$DEMO/.config' XDG_DATA_HOME='$DEMO/.local/share' XDG_STATE_HOME='$DEMO/.local/state' ZDOTDIR='$DEMO' herdr" >/dev/null
tt expect text "notes" --timeout 10000 >/dev/null
pause 1.5

tt record start "$OUT" --format "$FORMAT" --fps 30 >/dev/null
pause 1.2

# Open a folder that has no workspace yet: it gets one, built from the layout.
tt key press ctrl+b >/dev/null; tt key press f >/dev/null
tt expect text "~/projects/" --timeout 5000 >/dev/null
pause 1.5
slowly "web"
pause 1
tt key press Enter >/dev/null
pause 2.5

# Folders with a workspace show its agents; picking one focuses it.
tt key press ctrl+b >/dev/null; tt key press f >/dev/null
tt expect text "blocked" --timeout 5000 >/dev/null
pause 2
slowly "blog"
pause 1
tt key press Enter >/dev/null
pause 2.5

tt record stop >/dev/null
echo "recorded $OUT"
