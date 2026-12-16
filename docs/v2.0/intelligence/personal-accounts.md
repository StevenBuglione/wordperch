# Personal accounts in WordPerch

This preview connects accounts on a personal device. You can check a ChatGPT plan’s available models without sending a reading request. Keep using a disposable library for qualification. The [separate developer checks](provider-lab.md) are never a step in the reader's sign-in.

For an end-to-end sample on a private Linux computer, the [desktop Explain preview](provider-lab.md#desktop-explain-preview) has its own shortcuts, temporary reader and one-time review window. Practice is free. The ChatGPT shortcut can send one fixed fictional sentence after approval. Both close without changing your library.

## What a reader sees

**Settings → Intelligence** has three sections, decided in [#27](https://github.com/StevenBuglione/wordperch/issues/27) and listed here from top to bottom.

- **Your AI accounts.** One list, in this order:
  - each AI account the server offers ([#101](provider-sign-in.md)): connect, its state, when it was last used, and disconnect;
  - any key the [vault](../platform/credential-vault.md) still keeps that the server no longer offers, which the reader can remove;
  - any route this device still runs itself, marked **On this device** until [#171](https://github.com/StevenBuglione/wordperch/issues/171) retires it. A provider the server offers, or whose key the vault keeps, never appears here a second time;
  - a paired computer, when one is available.
- **Permissions.**
  - **By feature** chooses the model for each task.
  - Each account the server offers opens a page with the tasks it may run, who pays and what it receives. For a key that sends text off the server, the page also has **Sending your text**, the one-time consent and spend limits from [#17](implementation.md). The wording is what the provider declared for consent screens, and the server sends it with each account.
  - The sign-in sheet shows the same who-pays and what-it-receives lines before the reader connects.
- **Usage.** The reader's totals and limits, reported and unknown costs, and **Recent activity** with any unconfirmed charge.

**Settings → Connected accounts** keeps only the library account. A TV shows the accounts and permissions without controls, and never shows usage. The owner sees each reader's totals in **Admin → Readers**.

Choose a provider in the list. Sign in through the provider's own browser page, then return to WordPerch. There is no authorization code to copy into WordPerch.

| Connection | How it works | How to stop access |
| --- | --- | --- |
| ChatGPT | Open **Switch or add** and choose a separate account number for each sign-in or workspace. **Continue with ChatGPT** requests plan permission. The first verified plan grant shows a usage explanation. Identity alone gives no plan access. | **Sign out and revoke** ends this renewable session and clears local tokens. The client registration stays on this device for later sign-in. For an unconfirmed result, follow [OpenAI’s disconnect instructions](https://help.openai.com/en/articles/20001542-using-your-chatgpt-plan-in-other-apps-and-sites) for the intended account. Other sessions are separate. |
| OpenRouter | **Connect OpenRouter** creates a real personal key. Leave the limit at USD 0.01 with no reset. WordPerch checks the actual restrictions before saving it. This limit belongs to the account preview. | **Remove from this device** erases the local key. **Manage keys** opens [OpenRouter settings](https://openrouter.ai/settings/keys). Disable or delete only the matching new key there, including after an interrupted exchange. [Remote deletion requires a management key](https://openrouter.ai/docs/api/api-reference/api-keys/delete-keys). WordPerch never asks for one. |
| Claude | **Open Claude** takes you to Claude with no prompt or content. Where the household enables it, a [per-reader connection](providers.md#claude-subscription) runs your own Claude plan on the server after you sign in through Claude's own page. Nobody else can use it. WordPerch never offers its own Claude login. Console has separate billing. | **Sign out of Claude** runs Claude's own sign-out and removes your profile from the server. If that is unconfirmed, sign out at claude.ai. |
| Antigravity | An isolated desktop trial verified sign-in, discovery and one Gemini response. Reader tasks remain disabled. | No app credential is issued. |

The [Notes model preview](provider-lab.md#choose-a-model-in-notes) uses a separate temporary sign-in for the fictional passage. It does not read the ordinary account slots. Closing the launcher discards its sample notebook. Account management in a normal reader still cannot send your notes to a provider.

### Before you leave a reader profile

When you choose **Sign out**, **Change** under **Library and server**, or **Delete my profile**, WordPerch checks this reader’s accounts on this device. It skips the review if every slot is clear. The check reads local status without refreshing credentials, requesting models or sending reading data.

Open an account to disconnect it or follow up on an earlier warning. **Back to accounts** checks again. Even after the last connection is removed, you decide whether to leave. **Cancel** keeps you in WordPerch. It cannot undo a provider action you already chose.

You can continue if storage is locked or the desktop link is unavailable. Existing connections may remain. Reopen the same reader on this server and device to check them. Before deleting your profile or uninstalling the app, resolve outstanding warnings if you can. You could lose access to the local controls. Use provider settings to check any remaining access.

Signing out of WordPerch alone leaves provider access unchanged. A saved plan permission does not prove a session is still valid or authorize a particular model.

## Choose a preferred ChatGPT model

Use **Switch or add** at the top of ChatGPT to choose a numbered account. That number stays visible during sign-in. If only one plan is connected and no account needs attention, the Intelligence screen shows its preferred model beside its account number.

You can rotate or resize the window while signing in or choosing a model. The open page keeps your place without asking for another list. Leaving the page during sign-in asks the device to cancel. If the device can’t confirm cancellation, close the sign-in window or tap **Cancel** again. Review the account before trying another sign-in.

Open **Intelligence → ChatGPT** and check the account number. When plan permission is active, tap **Preferred model**. This step asks ChatGPT for the account’s [current model list](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference). It sends no question, book text or notes. Tap a model to remember it on this device. **Clear preference** works locally, even when the provider is unavailable.

Each workspace keeps its own choice until sign-out. Reopening the list checks availability again. If your choice disappears, WordPerch keeps its name visible and leaves the decision to you. At a limit, use **Manage usage**. An expired menu requires opening the list again.

This preference does not change **Default model**, grant reading access, start voice or send a sample. The preview can list a model before WordPerch has qualified it for a reading task. The separate Notes trial uses its own temporary account. See [test evidence and recovery](qualification.md#personal-model-preferences).

## Explain a saved highlight

This option requires the **personal Linux Explain preview** with a disposable library. The regular account launcher, household reader, TV and native apps keep it off. Use only synthetic text for qualification.

1. Open WordPerch Personal and choose **Intelligence → ChatGPT**. Sign in through your browser. Choose a preferred model for the account.
2. In **Notes**, choose a placed highlight of 12 to 450 characters. Open **Explain** and choose **Explain with ChatGPT**. A private book is ineligible. With multiple accounts, select the account number.
3. Check the passage, model, account number and cost in the separate desktop window. **Cancel** has keyboard focus. **Allow once** sends only the passage and explanation instructions to OpenAI. ChatGPT plan limits or credits apply, even if a sent request is interrupted. WordPerch checks model availability before approval and again before sending.
4. Review the explanation alongside the original passage. A highlighted detail on its own means the paraphrase did not pass validation. **Save to Notes** stores a verified explanation with the original citation. **Manage connection** returns to account controls. **Sign out and revoke** ends the provider session. Saving a note and signing out are independent.

**Stop**, closing the review window, or letting it expire before approval leaves the passage unsent. If a model has disappeared or lacks text support, check **Preferred model** again. No other model or account will run automatically.

## Understand your settings

**Default model** shows the effective default and where it runs. Tap it to change the model. **By feature** lists exceptions. A favorite has no effect on automatic selection until you turn on **Use favorites for Automatic**. When the selected model is unavailable, WordPerch keeps the preference. You can use the source passages instead.

**Recent activity** shows the last 20 study requests from the past 30 days. A count marked **unconfirmed** means WordPerch lost the outcome. It does not tell you whether a provider deducted credits. For a ChatGPT request, open **Manage usage** before trying again. The account preview cannot estimate or spend credits on books.

A row marked **On this device** reads the connection state on this device. It checks each account without refreshing tokens, listing provider models or sending text. When only a secondary workspace is connected, opening ChatGPT takes you straight to it. An expired or inaccessible connection takes priority for recovery. Select **Switch or add** to manage another one. Always check the selected number before signing out.

**Reading access** reports what the current app can do. Expand **Model capabilities** for the provider's possible inputs and outputs. This list does not authorize reading requests. TV shows the default, available server models and source-only reading. Use your phone or computer for settings and account changes. Personal credentials and recent requests stay off the TV.

## ChatGPT text and voice permissions

Use [Sign in with ChatGPT](https://developers.openai.com/siwc/token-sharing-open-source/sign-in) in an eligible open-source personal deployment. Keep [Responses](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference) as the protocol for qualified reading tasks. The [Codex App Server configuration](https://developers.openai.com/siwc/token-sharing-open-source/codex-app-server) can use the same grant and sends requests to Responses. WordPerch does not need a second login, a personal Codex profile, a shell or access to the reader's files. It does not launch Codex for this preview.

The [current limits](https://developers.openai.com/siwc/token-sharing-open-source/preview-limitations) allow image input on eligible models. This connection cannot supply image generation, transcription or live voice. The [separate private voice build](provider-lab.md#live-kotlin-voice-preview) uses its own official managed Codex login. It does not reuse this grant. The normal account screen describes only the direct text route. Follow [OpenAI's terms](https://openai.com/policies/sign-in-with-chatgpt-terms/) and recheck deployment eligibility, privacy notices and user consent before distribution.

## Device boundaries

- **Android debug preview.** Phone and tablet use the system browser, a temporary IPv4 loopback callback and a local AES-GCM vault. The key stays in Android Keystore. Records are bound to their slot and kept out of backups. A TV never opens the manager. Android release builds do not expose the preview.
- **Local Linux desktop preview.** Open **WordPerch Personal** to start the existing Kotlin/Wasm reader on this computer. A private JVM process opens the browser, runs the account adapters and uses Secret Service. It serves no HTML. It accepts a single local reader origin on IPv4 loopback. A one-use fragment is removed before routing and exchanged for a tab capability held only in memory. After two minutes unclaimed, twenty minutes idle or four hours total, open the launcher again. Reloading or switching readers also requires reopening it. Only use this preview with your own trusted local WordPerch installation on a private desktop. The local app trusts the first reader ID presented by that tab. This is not sufficient proof for paid work, shared machines or remote account access.
- **iPhone and iPad development preview.** Only the [explicitly enabled Debug host](qualification.md#native-apple-account-preview) supplies a ChatGPT adapter. Look under **Settings → Connected accounts → ChatGPT**. The same three slots are available under Intelligence. Sign-in uses Apple’s system authentication window. The app stores credentials in a private, device-only Keychain item. No OpenRouter key, text generation or voice connection is available here. Normal builds have no native account manager.
- **Other clients.** A normal browser tab and release builds can review provider details. They cannot acquire or revoke a login on another device. No credential travels through the household server. No automatic browser, server-side or paid API fallback is enabled.
- **Data.** The OS browser sees the provider authorization request. Sign-in processes the provider's account identity locally. ChatGPT stores the validated issuer-specific registration and current tokens in separate per-reader slots, using a stable host ID. OpenRouter saves only the verified key and its constraints. Book text, usage credentials and raw errors are excluded from the account command protocol. The server cannot invoke provider generation through this channel.

### If access might still be active

Choose **How to disconnect** for [OpenAI’s current instructions](https://help.openai.com/en/articles/20001542-using-your-chatgpt-plan-in-other-apps-and-sites). In the right ChatGPT account, go to **Settings → Security and login → Login connections → Sign in with ChatGPT**. Check the WordPerch connection before disconnecting it. Some identity-only connections have no disconnect option. A provider-wide disconnect can affect other sessions.

The account previews remember an unfinished sign-in or sign-out on the affected device. Open **Intelligence** and choose the provider with the warning. You can switch ChatGPT accounts while a different account needs attention. If storage is locked, unlock it and check again. The Linux preview currently reports a locked keyring as **signed out**. Unlock it and restart the app before choosing **Continue with ChatGPT**, or you will create a second connection.

| In Settings | What to do |
| --- | --- |
| **Finish sign-out** | Choose **Sign out and revoke** again. WordPerch has disabled the session and kept the information it needs to retry. |
| **Review access** | Check the matching connection in ChatGPT using **How to disconnect**. WordPerch could not confirm that provider access ended. |
| **Review keys** | Choose **Manage keys**. Check the matching OpenRouter key even if the browser never returned to WordPerch. Removing the local key leaves the remote key under your control. |

Once you have reviewed the provider account, **Dismiss warning** clears just this reminder and allows another sign-in. It cannot revoke a grant or disable a key. [Recovery after restart](qualification.md#account-recovery-after-restart) describes which devices were tested.

### Practice across two screens

[Companion Practice](provider-lab.md#companion-practice) opens a second, isolated reader on a disposable desktop installation. The reader asks for a fictional example in Intelligence. Match the six digits on both screens, choose the sample model on your computer and check the code again in the independent confirmation window. Decline if you did not start the request. Only the screen that asked can retrieve the simulated answer.

This exercise uses no credentials, real books, provider requests or credits. A TV can request the same sample in the [qualification checks](qualification.md#companion-approval). A paired display has no account or approval controls. Native account permissions remain separate.

## Packaging and adding providers

The builder runs `tools/dev/package-personal-desktop` on Linux. It produces a desktop entry under `apps/connector/build/personal` tied to this checkout, its Java runtime, libsecret and system opener. Set `WORDPERCH_PERSONAL_PORT` at build time for a local reader port other than 18792. Deploy the matching production Wasm directory at `/reader/`. The launcher neither starts a household server nor changes the reader's login. A future installer needs to include and update these dependencies. This workstation build is not a portable installer.

For the optional Explain build, run `tools/dev/package-personal-desktop --explain` with JDK 21. The launcher is `apps/personal/build/preview/wordperch-personal.desktop`. Start the matching server separately with a fresh private state, `WORDPERCH_PERSONAL_PASSAGES=1`, both `WORDPERCH_PORT` and `WORDPERCH_LOCAL_PORT` set to the launcher port, and `WORDPERCH_BIND_ADDRESS=127.0.0.1`. Leave the public origin, base path, demo flags and local model settings unset. Do not proxy, share or point this preview at household state. See the [isolated exercise](qualification.md#saved-passage-explain) for a fully disposable setup. On NixOS the `--explain` launcher also sets the library path the review window's renderer needs. Without it the window cannot open and every request is declined unsent. The [restart run](qualification.md#installed-personal-app-across-restarts) exercises the installed entry with a private keyring.

1. Add a distinct authorization route and capability ceiling in [Providers.kt](../../../shared/core/src/commonMain/kotlin/wordperch/study/providers/Providers.kt) and a local, licensed mark in [ProviderIcons.kt](https://github.com/StevenBuglione/wordperch/blob/db864662113a2885e69f3836181da25b6b8e7a00/ui/kit/src/commonMain/kotlin/wordperch/ui/kit/ProviderIcons.kt). Describe the account type and the exact removal behavior.
2. Implement the adapter under [shared/accounts](../../../shared/accounts/src/main/kotlin/wordperch/connector). Allowlist endpoints and credential types. Keep HTTP clients, OS storage and the system browser on the device. Add the route to supported devices only after review.
3. Parse provider model metadata by direction. Recorded audio and live voice are independent. The intersection of route, model, account and qualified task must allow the requested input and output. Missing evidence gives no capability. Only the separately enabled personal Explain preview connects a saved preference to a task.
4. Exercise login, rejection, cancellation, profile changes, revocation, billing and failure cases in [qualification](qualification.md). Run the shared screen catalog, Android builds and the packaged synthetic browser test before opt-in account checks. Never use a private library as test input.

## Dashboard checks

On December 13, 2026, the production Kotlin/Wasm UI in Chromium 156 and Playwright WebKit 27.2 on Linux used simulated accounts on a disposable library. [The packaged account checks](../../../tests/integration/intelligence_demo.py) covered all four status reads, switching workspaces, sign-in, model selection, confirmed revocation, explicit cancellation and leaving with Escape during sign-in. Removing a key kept **Review keys** visible across navigation until explicit dismissal. The intercepted Claude link carried no referring address or reading material. Browser storage contained no test credentials. No provider was contacted. Compose catalog captures covered phones and tablets in both orientations, web and the read-only TV summary. Physical Safari, real account persistence, TV handoff and physical input verification remain open.

## Live account checks

On December 12, 2026 the production Kotlin/Wasm account UI in Chromium 156 on Linux started real browser sign-ins from a 402 × 874 viewport. An isolated test host used the same desktop bridge and account runtime. Its vault retained the existing registration but held all renewable sessions and keys only in process memory. This check does not establish persistent credential recovery after restarting the packaged app.

* ChatGPT returned plan permission, nine model choices and a verified GPT-6.1-Sol response to a single fictional sentence through a separate one-shot test pipe. **Sign out and revoke** returned a confirmed revocation. The website itself cannot ask the account bridge to run generation.
* OpenRouter verified the personal key, a non-resetting USD 0.01 limit and available credit. **Remove from this device** returned local removal. The operator separately disabled the new key at OpenRouter and verified zero usage. No upstream request was made.
* A disposable API 36 x86-64 Android emulator exercised the v2.0.0 debug screens, the browser intent and cancellation. Its only browser handler was a WebView test shell. No real account was entered or authorized there. Release Android, native iOS, physical microphones and device-specific account storage remain unqualified.

The WordPerch callback now replaces the query string in the current browser entry with the callback path. The provider-managed Codex success screen is outside this handler. Close completed sign-in tabs and avoid sharing their URLs or including them in diagnostics.
