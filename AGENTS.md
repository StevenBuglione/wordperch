# AGENTS.md

Project-specific guidance for AI coding agents.

For 2.0 work on this branch, start with the [WordPerch 2.0 implementation plan](docs/v2.0/README.md).

For WordPerch Intelligence, read the [current implementation and verification record](docs/v2.0/intelligence/implementation.md) before the [Intelligence plan](docs/v2.0/11-intelligence.md). Keep personal providers disabled until the account, distribution and task pass their [qualification checks](docs/v2.0/intelligence/qualification.md). Run experiments with synthetic material outside the private Kavita Playground.

For the reader and UI redesign (Focus · Listen · Page, Liquid Glass controls), start with the [UI lockdown handoff](docs/tv-redesign/ux-lockdown-handoff.md): what's built, what's left, and how to test live in the Playground. It maps the agreed design to ordered work packets, migration responsibilities and release gates.

Read the [contributor handbook](docs/contributing/README.md) to find the active runtime, authoritative state, debug commands, and relevant acceptance checks. Treat older audits and approved plans as design history unless the current code and verification ledger confirm the behavior. State the tested transport, build and hardware when handing off a user-facing change.

## WordPerch 2.0 UI and web ownership

The only supported web client is [`apps/web-kmp`](apps/web-kmp), built with Kotlin/Wasm and Compose Multiplatform. This includes the reader, setup, administration and Intelligence. The server serves it at `/reader/`. Use this rule whenever an older plan, audit or generated instruction disagrees.

- Implement shared screens in `ui/screens`, reusable controls in `ui/kit`, design tokens in `ui/tokens` and client behavior in `shared/client`. The browser, Android phone/tablet/TV and iPhone/iPad share the Compose UI. Keep browser integration in the Wasm source sets and web host.
- Use `ui/catalog` for the desktop Playground and screenshot review. Verify browser-specific behavior in the production Wasm build as well.
- The root V1 React, Astryx, Vite and Capacitor sources are legacy migration references. Do not extend them, restore a second web client, run their UI tools or use their output as a 2.0 release check. Root `dist/` is never a 2.0 web artifact.
- Build and check the browser distribution with `./gradlew :apps:web-kmp:verifyWebDistribution`. Use `tools/dev/gradlew` on the NixOS workstation. For shared UI changes run `:ui:kit:desktopTest`, `:ui:screens:desktopTest` and the relevant [Playground checks](docs/tv-redesign/ux-lockdown-handoff.md).

See [the contributor guide](docs/contributing/README.md#wordperch-20) for the production output, local server and other platform checks.
