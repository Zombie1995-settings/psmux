```
╔═══════════════════════════════════════════════════════════╗
║   ██████╗ ███████╗███╗   ███╗██╗   ██╗██╗  ██╗            ║
║   ██╔══██╗██╔════╝████╗ ████║██║   ██║╚██╗██╔╝            ║
║   ██████╔╝███████╗██╔████╔██║██║   ██║ ╚███╔╝             ║
║   ██╔═══╝ ╚════██║██║╚██╔╝██║██║   ██║ ██╔██╗             ║
║   ██║     ███████║██║ ╚═╝ ██║╚██████╔╝██╔╝ ██╗            ║
║   ╚═╝     ╚══════╝╚═╝     ╚═╝ ╚═════╝ ╚═╝  ╚═╝            ║
║     Born in PowerShell. Made in Rust. 🦀                 ║
║          Terminal Multiplexer for Windows                 ║
╚═══════════════════════════════════════════════════════════╝
```

<p align="center">
  <strong>The native Windows tmux. Born in PowerShell, made in Rust.</strong><br/>
  Full mouse support · tmux themes · tmux config · 90+ commands · blazing fast
</p>

<p align="center">
  <a href="#installation">Install</a> ·
  <a href="#usage">Usage</a> ·
  <a href="docs/tutorials/getting-started-windows.md">Get Started</a> ·
  <a href="docs/use-cases.md">Use Cases</a> ·
  <a href="docs/README.md#tutorials">Tutorials</a> ·
  <a href="docs/claude-code.md">Claude Code</a> ·
  <a href="docs/architecture.md">Architecture</a> ·
  <a href="docs/features.md">Features</a> ·
  <a href="docs/compatibility.md">Compatibility</a> ·
  <a href="docs/performance.md">Performance</a> ·
  <a href="docs/plugins.md">Plugins</a> ·
  <a href="docs/keybindings.md">Keys</a> ·
  <a href="docs/scripting.md">Scripting</a> ·
  <a href="docs/configuration.md">Config</a> ·
  <a href="docs/mouse-ssh.md">Mouse/SSH</a> ·
  <a href="docs/faq.md">FAQ</a> ·
  <a href="#related-projects">Related Projects</a>
</p>

---

# psmux

**The real tmux for Windows.** Not a port, not a wrapper, not a workaround.

psmux is a **native Windows terminal multiplexer** built from the ground up in Rust. It uses Windows ConPTY directly, speaks the tmux command language, reads your `.tmux.conf`, and supports tmux themes. All without WSL, Cygwin, or MSYS2.

> 💡 **Tip:** psmux ships with `tmux` and `pmux` aliases. Just type `tmux` and it works!

👀 On Windows 👇

![psmux in action](demo.gif)

## Installation

### Using WinGet

```powershell
winget install psmux
```

### Using Cargo

```powershell
cargo install psmux
```

This installs `psmux`, `pmux`, and `tmux` binaries to your Cargo bin directory.

### Using Scoop

```powershell
scoop bucket add psmux https://github.com/psmux/scoop-psmux
scoop install psmux
```

### Using Chocolatey

```powershell
choco install psmux
```

#### Replace the Chocolatey binaries with a local Windows build

Run `cargo build --release -p psmux --bins` from the repository root.
Save your work and close the psmux clients and servers before a manual replacement.
Open PowerShell as administrator in the repository root.

```powershell
$ErrorActionPreference = 'Stop'
$tools = 'C:\ProgramData\chocolatey\lib\psmux\tools'
$backup = New-Item -ItemType Directory -Path "$tools\backup-$(Get-Date -Format yyyyMMdd-HHmmss)"
$names = 'psmux.exe', 'tmux.exe', 'pmux.exe'
foreach ($name in $names) { Copy-Item "$tools\$name" $backup.FullName }
foreach ($name in $names) { Copy-Item "target\release\$name" $tools -Force }
```

Keep the Chocolatey launchers in `C:\ProgramData\chocolatey\bin`.
They now start the local build for all users. Existing servers keep the old code until they exit.
To restore the original files, close the clients and servers. Copy the three files
from the backup directory back into `tools`. A Chocolatey upgrade can replace the local build.

#### Native pane actions in this fork

The server runs `pane-action` directly. No external resize program is required.
Merge [the psmux bindings](examples/pane-action.conf) into `~/.psmux.conf`.
For Alacritty on Windows, merge [the keyboard entries](examples/pane-action.alacritty.toml)
into the existing bindings. Replace duplicate entries. Remove the old helper hooks.
Start a new server to use the updated executable. Save your work before you exit an old server.

| Keys | Command | Result |
| --- | --- | --- |
| Ctrl+Alt+Shift+Left | `pane-action shrink` | Move each available divider toward the active pane. |
| Ctrl+Alt+Shift+Right | `pane-action grow` | Move each available divider away from the active pane. |
| Ctrl+K then Ctrl+T | `pane-action toggle-maximize` | Maximize the active pane. Repeat to equalize the splits. |
| Ctrl+J | `pane-action toggle-terminal` | Show or hide the full-width bottom group. |
| Ctrl+Shift+E | `pane-action toggle-broot` | Show or hide the broot pane on the right. |
| Ctrl+Shift+W | `kill-pane` | Close the active pane. |
| Ctrl+Alt+Shift+Comma or Period | `select-pane -Z -t -` or `select-pane -Z -t +` | Select the previous or next pane. |

Each step uses 5% of the window width and 3% of its height.
A pane can shrink to 20 columns and 10 rows. A smaller pane keeps its current size as the limit.
Use `pane-action reset` to equalize the splits and leave maximize mode.
The server skips pane actions in zoomed windows and when a floating pane has focus.

Ctrl+J uses the last group in a vertical root split. If there is no such group,
it creates a full-width pane in the lower third of the window.
When you hide the group, the server moves it to a temporary window in the same session.
Press Ctrl+J in the original window to restore the group and its focused pane.
The server saves the group height in rows for each window.
The group stays alive while hidden. Closing its temporary window ends those panes.

The broot binding uses the local build in `E:\Programs\Terminal\broot-bin`.
Run `Build-TerminalBroot.ps1` from the parent Terminal repository to build it.
Set `@broot-command` to the executable path if your installation differs.
The first press opens broot in the active directory at 25% of the window width.
Press again to move the running pane to a temporary window in this session.
Press the same keys in the original window to restore the pane and its selection.
The server saves the width in columns when you hide the pane.
Each window has its own width. A smaller window can limit the restored width.
The format variable `#{psmux_toggle_broot}` returns `1` on servers with this action.
The local broot build opens a text file on a single click or Enter.
It uses a new tab in the leftmost micro pane in the same window.
If two editors have the same left edge, it uses the upper one.
If no editor is running, it starts micro on the left with half the window width.
The click behavior requires the local broot build and its `open_micro` verb.

### From GitHub Releases

Download the latest `.zip` from [GitHub Releases](https://github.com/psmux/psmux/releases) and add to your PATH.

### From Source

```powershell
git clone https://github.com/psmux/psmux.git
cd psmux
cargo build --release
```

Built binaries:

```text
target\release\psmux.exe
target\release\pmux.exe
target\release\tmux.exe
```

### Docker (build environment)

A ready-made Windows container with Rust + MSVC + SSH for building psmux:

```powershell
cd docker
docker build -t psmux-dev .
docker run -d --name psmux-dev -p 127.0.0.1:2222:22 -e ADMIN_PASSWORD=YourPass123! psmux-dev
ssh ContainerAdministrator@localhost -p 2222
```

See [docker/README.md](docker/README.md) for full details.

### Requirements

- Windows 10 or Windows 11
- **PowerShell 7+** (recommended) or cmd.exe
  - Download PowerShell: `winget install --id Microsoft.PowerShell`
  - Or visit: https://aka.ms/powershell

## Why psmux?

If you've used tmux on Linux/macOS and wished you had something like it on Windows, **this is it**. Split panes, multiple windows, session persistence, full mouse support, tmux themes, 90+ tmux-compatible commands (run `psmux list-commands` for the live list), 140+ format variables, 53 vim copy-mode keys. Your existing `.tmux.conf` works. Full details: **[docs/features.md](docs/features.md)** · **[docs/compatibility.md](docs/compatibility.md)**

## Usage

Use `psmux`, `pmux`, or `tmux`. They're identical:

```powershell
psmux                        # Start a new session
psmux new-session -s work    # Named session
psmux ls                     # List sessions
psmux attach -t work         # Attach to a session
psmux list-commands          # List every command psmux accepts
psmux --help                 # Show help
```

## Claude Code Agent Teams

psmux has first-class support for Claude Code agent teams. When Claude Code runs inside a psmux session, teammate agents automatically spawn in separate tmux panes instead of running in-process.

```powershell
psmux new-session -s work    # Start a psmux session
claude                       # Run Claude Code, agent teams just work
```

No extra configuration needed. Full guide: **[docs/claude-code.md](docs/claude-code.md)**

## Documentation

The full index with one line summaries of every page lives in **[docs/README.md](docs/README.md)**. AI assistants and crawlers can start from **[llms.txt](llms.txt)**.

### Tutorials

| Tutorial | What you will learn |
|----------|---------------------|
| **[Getting Started on Windows](docs/tutorials/getting-started-windows.md)** | Install, first session, prefix key, splits, detach and reattach, first config, Windows Terminal profile |
| **[Cross Platform tmux Scripts](docs/tutorials/cross-platform-tmux-scripts.md)** | Write one tmux automation script that runs unchanged on Windows (psmux), Linux and macOS (tmux) |
| **[Terminal AI Agents and TUIs](docs/tutorials/terminal-agents-and-tuis.md)** | Run Claude Code, Codex CLI, Gemini CLI, neovim, lazygit and other TUIs in scripted multi pane layouts |
| **[Dev Environment Layouts](docs/tutorials/dev-environment-layouts.md)** | Multi window and multi pane project sessions, layout presets, bootstrap scripts, save and restore |

### Guides and reference

| Topic | Description |
|-------|-------------|
| **[Windows Use Cases](docs/use-cases.md)** | Practical Windows scenarios: startup services, AI agents, dashboards, remote admin |
| **[Architecture](docs/architecture.md)** | How psmux multiplexes natively: client/server, one ConPTY per pane, input and output paths, warm pool |
| **[Features](docs/features.md)** | Full feature list: mouse, copy mode, layouts, format engine |
| **[Compatibility](docs/compatibility.md)** | tmux command/config compatibility matrix |
| **[Performance](docs/performance.md)** | Benchmarks and optimization details |
| **[Key Bindings](docs/keybindings.md)** | Default keys and customization |
| **[Scripting](docs/scripting.md)** | Commands, hooks, targets, pipe-pane |
| **[Command Reference](docs/tmux_args_reference.md)** | Per-command flag tables |
| **[Configuration](docs/configuration.md)** | Config files, options, environment variables |
| **[Multi-Shell](docs/multi-shell.md)** | Running pwsh, cmd, Git Bash, WSL, and nushell side by side |
| **[Pane Titles](docs/pane-titles.md)** | Pane titles, border labels, and why pwsh shows a path |
| **[Chooser Preview](docs/preview.md)** | Live preview pane in choose-tree and choose-session |
| **[Warm Sessions](docs/warm-sessions.md)** | The pre-spawned server behind instant session creation |
| **[Diagnostics](docs/diagnostics.md)** | Debug logs, crash logs, state files, what to attach to a bug report |
| **[Plugins & Themes](docs/plugins.md)** | Plugin ecosystem: Catppuccin, Dracula, Nord, and more |
| **[Mouse Over SSH](docs/mouse-ssh.md)** | SSH mouse support and Windows version requirements |
| **[Control Mode](docs/control-mode.md)** | The `-C` / `-CC` wire protocol for IDE and plugin authors |
| **[iTerm2 Control Mode](docs/iterm2-control-mode.md)** | Driving psmux from the iTerm2 tmux gateway over SSH |
| **[Developer Integration](docs/integration.md)** | Driving psmux from Python, Node.js, Go, Rust, and libtmux |
| **[Claude Code](docs/claude-code.md)** | Agent teams integration guide |
| **[FAQ](docs/faq.md)** | Common questions and answers |

## Related Projects

<table>
  <tr>
    <td align="center" width="50%">
      <a href="https://github.com/psmux/pstop">
        <img src="https://psmux.github.io/media/pstop/pstop-demo.jpg" width="400" alt="pstop showing per-core CPU bars and the process list" /><br/>
        <b>pstop</b>
      </a><br/>
      <sub>htop for Windows: real-time system monitor with per-core CPU bars, tree view, 7 color schemes</sub><br/>
      <code>cargo install pstop</code>
    </td>
    <td align="center" width="50%">
      <a href="https://github.com/psmux/psnet">
        <img src="https://raw.githubusercontent.com/psmux/psnet/master/image.png" width="400" alt="psnet screenshot" /><br/>
        <b>psnet</b>
      </a><br/>
      <sub>Real-time TUI network monitor: live speed graphs, connections, traffic log, packet sniffer</sub><br/>
      <code>cargo install psnet</code>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <a href="https://github.com/psmux/Tmux-Plugin-Panel">
        <img src="https://raw.githubusercontent.com/psmux/Tmux-Plugin-Panel/master/screenshot.png" width="400" alt="Tmux Plugin Panel screenshot" /><br/>
        <b>Tmux Plugin Panel</b>
      </a><br/>
      <sub>TUI plugin & theme manager for tmux and psmux: browse, install, update from your terminal</sub><br/>
      <code>cargo install tmuxpanel</code>
    </td>
    <td align="center" width="50%">
      <a href="https://github.com/psmux/omp-manager">
        <img src="https://raw.githubusercontent.com/psmux/omp-manager/master/screenshot.png" width="400" alt="OMP Manager screenshot" /><br/>
        <b>OMP Manager</b>
      </a><br/>
      <sub>Oh My Posh setup wizard: browse 100+ themes, install fonts, configure shells automatically</sub><br/>
      <code>cargo install omp-manager</code>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <a href="https://github.com/psmux/DeskVNC">
        <img src="https://psmux.github.io/media/DeskVNC/agent.jpg" width="400" alt="DeskVNC screenshot" /><br/>
        <b>DeskVNC</b>
      </a><br/>
      <sub>VNC, RDP and SSH client for Windows, macOS and Linux, with an MCP server so AI agents can drive remote desktops</sub><br/>
      <code>github.com/psmux/DeskVNC/releases</code>
    </td>
    <td align="center" width="50%">
      <a href="https://github.com/psmux/GodwinMix">
        <img src="https://psmux.github.io/media/GodwinMix/live-switching.jpg" width="400" alt="GodwinMix web UI" /><br/>
        <b>GodwinMix</b>
      </a><br/>
      <sub>Live video mixer in Rust: headless core, web UI, desktop app, MCP for agents</sub><br/>
      <code>docker compose up</code>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <a href="https://github.com/psmux/TerminalMap">
        <img src="https://psmux.github.io/media/TerminalMap/zoom-berlin.jpg" width="400" alt="TerminalMap rendering Berlin" /><br/>
        <b>TerminalMap</b>
      </a><br/>
      <sub>OpenStreetMap vector tiles rendered in your terminal, as an app and a Rust library</sub><br/>
      <code>cargo install terminalmap</code>
    </td>
    <td align="center" width="50%">
      <a href="https://github.com/psmux/vigil">
        <img src="https://psmux.github.io/media/vigil/vigil-views.jpg" width="400" alt="vigil dashboard" /><br/>
        <b>vigil</b>
      </a><br/>
      <sub>Security dashboard for Linux servers: attack radar, every listening port with its risk, a 0 to 100 security score</sub><br/>
      <code>build from source</code>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <a href="https://github.com/psmux/browserglass">
        <img src="https://raw.githubusercontent.com/psmux/psmux/master/docs/media/readme/browserglass.jpg" width="400" alt="browserglass: an agent drives one browser tab while a person watches the wall" /><br/>
        <b>browserglass</b>
      </a><br/>
      <sub>Stream real Chrome browsers into any web page, drive them from code or AI agents, and hand control to a person at any moment</sub><br/>
      <code>pnpm install &amp;&amp; pnpm -r build</code>
    </td>
    <td align="center" width="50%">
      <a href="https://github.com/psmux/tmuxtop">
        <img src="https://psmux.github.io/media/tmuxtop/tmuxtop-live.jpg" width="400" alt="tmuxtop live process view" /><br/>
        <b>tmuxtop</b>
      </a><br/>
      <sub>A top for tmux: every process in every session, with session navigation, export and backup</sub><br/>
      <code>pip install psutil</code>
    </td>
  </tr>
</table>

Every project, with live demos: **[psmux.github.io](https://psmux.github.io)**

## License

MIT

## Contributing

Contributions welcome: bug reports, PRs, docs, and test scripts via [GitHub Issues](https://github.com/psmux/psmux/issues).

Filing a bug? See [docs/diagnostics.md](docs/diagnostics.md) for the logs and state files to attach.

If psmux helps your Windows workflow, consider giving it a ⭐ on GitHub!

## psmux in Numbers

[![psmux live statistics: stars, forks, contributors, companies, universities and countries](https://psmux.pages.dev/stats-card.svg)](https://psmux.pages.dev)

---

<p align="center">
  Made with ❤️ for PowerShell using Rust 🦀
</p>
