# aiSuited

**English** · [Español](README.es.md) · [Português](README.pt.md)

aiSuited is a free desktop poker tracker for reviewing your own hands after a session. Import a finished hand history, see how often you made a particular decision, and replay the hands behind the number. Your library stays on your computer. Poker player, coach and developer Ewald Mahr (Spewtard) built aiSuited with feedback from his students and friends.

## Install on Windows or Linux

Choose **aiSuited** for the full interface or **aiSuited Lite** for a black-and-white interface without animations or transparency. The editions install separately and calculate the same statistics from the same hand formats.

- [Download guide in English](https://aisuited.net/en/download) · [Latest installers and checksums](https://github.com/fastestShipper/aisuited-descargas/releases/latest)
- Windows PowerShell — `irm https://aisuited.net/install.ps1 | iex` · Lite — `irm https://aisuited.net/lite.ps1 | iex`
- Linux — `curl -fsSL https://aisuited.net/install.sh | sh` · Lite — `curl -fsSL https://aisuited.net/lite.sh | sh`

The scripts verify the SHA-256 checksum before installing and run without administrator privileges.

## Search your hands

In **Overview**, type “I called the river and lost.” or tap one of the examples. With an empty library, **Open four sample hands** uses the temporary sample. The search reads the finished hands of your whole local profile. Check the conditions and the count before choosing **View hands**. You can correct the phrase, edit the filter, or narrow the last search with “Now only NLHE.”

The search runs on your computer and uses no AI, agent, connection or account. It is a fixed grammar for the phrases and poker slang listed in the [glossary](GLOSARIO.md) (in Spanish), such as “RFI HJ 20-30bb,” “Fold BB vs cbet flop” or “3bet pot, x/c flop and x/r turn,” and for combinations of them. Spanish has the widest vocabulary, and accents are optional. Common English poker terms also work, for example “Show me hands where I called on the river and lost.” Portuguese works only for a limited set of words, such as “Paguei no river e perdi.” Month names with a year (“enero 2026”) are read in Spanish only. German, Chinese and Russian sentences are not understood: in those interface languages the app suggests short English shorthand such as “call river lost.”

It is not free conversation. It does not work out effective stack, bubble phase, ICM, board texture or bet sizes. If a word or condition is not recognized, the search applies no filter, shows which words it did not understand, and offers **Create filter**. Negations such as “no” or “never” and unsupported combinations also apply no filter and ask you to check the conditions. Excluding 3-bet pots is supported, as in “BB 20-40bb sin botes 3bet.” Your stack is the one at the start of the hand, the minimum pot is the final pot before it is paid out, and PKO requires a tournament name that identifies it as progressive.

In **Overview → Scenarios** you can search by name, author or conditions and try the 46 sample phrases from the glossary. The sample-phrase list appears when the interface is set to Spanish. After a search, choose **Save scenario** to reuse the filter or **Share scenario** to copy it. Check the name and dates before sending it. The text contains the conditions and the name, with no hands or results. Whoever receives it can paste it into **Import scenario**, see how many hands match their own library, and save it even if they have no hands yet.

## Share a decision

Open a finished hand in **Replayer → Share hand**. Under **Content**, choose a decision to ask “What would you do?” with all earlier actions. Your answer, the cards still to come and the outcome stay hidden. **Full hand with result** also includes the later actions and the payout. Both views show your cards, and players appear by position, not by name.

Choose the layout in the preview. **Classic** emphasizes cards and amounts. **Table** puts your seat at the bottom in gold, marks the button with a D, and shows each player's position, remaining chips and bet on the street. Players who folded appear dimmed. The app remembers the last layout for each profile, and changing it keeps the decision, size and unit.

Choose Instagram Stories (vertical), WhatsApp and Discord (square) or X (horizontal). A long hand is split into numbered images you can page through with **Previous** and **Next**. **Save all PNGs** creates a new folder wherever you choose, and you can also copy the visible image or use **Show in folder** after saving. aiSuited generates the files locally and does not access your accounts.

## Review your first session

1. Open **Help** to try four fictional hands in a temporary library. To review your own play, choose a player profile and open a finished hand history or its folder. aiSuited remembers authorized folders and skips duplicates on reimport.
2. Pick one of the 50 personal statistics in the summary. Inspect how often you took the action and how many opportunities you had. Open a hand, replay it street by street, and flag a decision with a note.
3. Narrow the same set of hands by session, tournament or saved filter. Create portable rules, export results to CSV, or save and restore a local backup.

The results graph separates cash and tournament currencies. It shows actual winnings, showdown and non-showdown results, and an all-in adjustment where enough information is available for your NLHE or PLO4 high hands. Preflop equity is estimated. The coverage indicator counts hands with sufficient data. To fill gaps in an older library, reimport the original histories.

The interface and six math exercises are available in English, Spanish, Portuguese, German, Chinese and Russian. The five poker-room guides and the 178-entry WikiPoker glossary included in the app are available in English, Spanish and Portuguese. The other interface languages use English for this material. The library works offline. [Tested hand-history formats (Spanish)](qa/cobertura-formatos.md)

## Use aiSuited with an AI agent

Ask a local coding agent to connect to aiSuited, then ask it to find hands, build a filter or review a tournament. The official MCP connector is part of the executable. [Agent guide in English](https://aisuited.net/en/agent)

```sh
aisuited mcp instalar
```

This registers the connector with supported clients installed on your computer, including Claude Code, Codex, Grok Build, Antigravity, opencode and Hermes. The command names work as written in every language. In Windows PowerShell, run `& "$env:LOCALAPPDATA\aiSuited\aisuited.exe" mcp instalar`. Use `aisuited mcp desinstalar` to unregister. Existing custom fields are preserved. Direct edits to an existing configuration file leave a dated backup beside it. Hermes uses `config.yaml`. opencode accepts `opencode.json` and `opencode.jsonc`.

For Lite, use `aisuited-lite` in place of `aisuited`. On Windows its executable is `%LOCALAPPDATA%\aiSuited Lite\aisuited-lite.exe`. It registers under its own name and uses its own library. AppImage users should register again after moving the file.

`aisuited mcp config` prints manual setup instructions, including a generic JSON configuration. It also checks the OS, architecture, RAM and available logical processors. It suggests the full edition with at least 7 GiB of RAM and four available logical processors, and Lite for lower or unknown specifications. Try `aisuited mcp --ejemplo` to use synthetic hands.

| MCP tools | What you can review |
| --- | --- |
| `estado`, `catalogo` | Active profile, library size, recalculation status, statistic definitions and filter fields |
| `buscar_manos` | Hands matching app filters or saved rules |
| `leer_numeros`, `curva_resultados` | Action counts and opportunities, custom stats, grouped results and the results graph |
| `listar_sesiones`, `listar_torneos` | Sessions and tournaments with filters to review them |
| `ver_mano`, `abrir_en_replayer` | A hand step by step or in the desktop replayer |
| `listar_reglas`, `probar_regla`, `guardar_regla`, `quitar_regla` | List, test, save or remove filters and custom stats |
| `listar_marcas`, `marcar_decision`, `anotar_decision` | Flagged decisions, tags, notes and review status |

The connector communicates over standard input and output and reads the active profile locally. Your agent provider handles any data the agent reads. The connector can save filters, custom stats, flags and notes. Use `--solo-lectura` for read-only access. Return to the app window to see changes. In version 0.3.3, the app and connector work with imported hand histories without checking which programs are running. [Changelog](CHANGELOG.md). [Fair play](https://aisuited.net/en/fair-play)

To create scenarios with an agent, ask it to “Check whether I already have a filter for river calls I lost in NLHE. If not, create it and tell me how many hands it finds before saving it.” The [scenario guide for agents](skills/aisuited-escenarios/SKILL.md) (in Spanish) is included in the connector as the resource `aisuited://skills/aisuited-escenarios/SKILL.md`. If your client only supports tools, the agent can request it from `catalogo` with `{"guia":"escenarios"}`. To search rules by text, use `listar_reglas` with `{"buscar":"river NLHE"}`.

## Build and test

Clone with `git clone https://git.aisuited.net/aisuited`, then `cd aisuited`. aiSuited uses Rust and Tauri 2. Linux builds require the GTK 3 and WebKitGTK 4.1 development packages. Windows builds require MSVC and WebView2. [Platform prerequisites](https://v2.tauri.app/start/prerequisites/)

From the repository root:

```sh
cargo test --locked --no-default-features
node --test "qa/*.test.cjs"
cargo test --locked --workspace
cargo build --locked --release
```

Generate two hand-history files with four synthetic hands and a matching ZIP archive with `python3 qa/generar.py muestras`. The river filter should match two hands, and reimporting the files should leave four hands in the library. The UI language check in `qa/idiomas-linux.py` walks through the sample in English and Portuguese and reports remaining Spanish text.

Lite shares the same program and uses `escritorio/tauri.lite.conf.json` for its identifier, executable and icon directory. To build its installer, run `cd escritorio && npx @tauri-apps/cli@2.13.0 tauri build --config tauri.lite.conf.json`. The [release workflow](.github/workflows/version.yml) builds and tests both editions on Windows and Linux, packages checksums in `SHA256SUMS` and exercises the installed app.

## License, contributions and credits

The [aiSuited Community License](LICENSE) lets you use, study, modify and share the tracker for free, including with students. Resale and white-label distribution are restricted. The Spanish license text governs. [English reference translation](LICENSE.en.md)

The repository guides below are in Spanish.

- [Contribute](CONTRIBUTING.md) a bug report, an idea or a code change. Use fictional hands in public examples.
- [Security and fair play](SECURITY.md) · [Data handling and the feedback form](SEGURIDAD.md)
- [Developer and agent guide](AGENTS.md) · [Customization](PERSONALIZACION.md) · [Contribute a palette](ui/temas/README.md)

The hand readers and data model were adapted from the author's [aiSuited Rust engine](escritorio/LICENSE-MOTOR). The interface originated in aiSuited's Grafito desktop. The Cristal theme credits its Control App glass effects in [vidrio.css](ui/vidrio.css) and [vidrio.js](ui/vidrio.js). It uses [Plus Jakarta Sans](ui/fonts/OFL-plus-jakarta.txt) and draws on the Omarchy Liquid Glass palette. Appearance can import an Omarchy theme's `colors.toml`. Third-party notices are in section 10 of the license.
