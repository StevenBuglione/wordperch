# Personal accounts in WordPerch

Every AI account is held by your WordPerch server. No phone, tablet, browser or TV keeps an AI sign-in of its own. The trials that did were [retired](implementation.md#device-side-runtime-retired-2026-12-17).

## What a reader sees

**Settings → Intelligence** has three sections, decided in [#27](https://github.com/StevenBuglione/wordperch/issues/27) and listed here from top to bottom.

- **Your AI accounts.** One list, in this order:
  - each AI account the server offers ([#101](provider-sign-in.md)): connect, its state, when it was last used, and disconnect;
  - any key the [vault](../platform/credential-vault.md) still keeps that the server no longer offers, which the reader can remove.
- **Permissions.**
  - **By feature** chooses the model for each task.
  - Each account the server offers opens a page with the tasks it may run, who pays and what it receives. For a key that sends text off the server, the page also has **Sending your text**, the one-time consent and spend limits from [#17](implementation.md). The wording is what the provider declared for consent screens, and the server sends it with each account.
  - The sign-in sheet shows the same who-pays and what-it-receives lines before the reader connects.
- **Usage.** The reader's totals and limits, reported and unknown costs, and **Requests and costs** (**Recent activity** on wider screens) with any unconfirmed charge.

**Settings → Connected accounts** keeps only the library account. A TV shows the accounts and permissions without controls, and never shows usage. The owner sees each reader's totals in **Admin → Readers**.

Choose a provider in the list. Sign in through the provider's own browser page, then return to WordPerch.

| Connection | How it works | How to stop access |
| --- | --- | --- |
| ChatGPT | The admin who installed it signs in with a code from OpenAI's own page. See [ChatGPT](providers.md#chatgpt). | **Disconnect** removes the sign-in from the server. To check or end access, use **Settings → Security and login → Login connections** in ChatGPT. |
| OpenRouter | Each reader adds a key of their own. The server keeps it in the [vault](../platform/credential-vault.md). See [OpenRouter](providers.md#openrouter). | Removing the key takes it off the server. It still works at OpenRouter until you disable or delete it in [OpenRouter settings](https://openrouter.ai/settings/keys). |
| Claude | **Open Claude** takes you to Claude with no prompt or content. Where the household enables it, a [per-reader connection](providers.md#claude-subscription) runs your own Claude plan on the server after you sign in through Claude's own page. Nobody else can use it. WordPerch never offers its own Claude login. Console has separate billing. | **Sign out of Claude** runs Claude's own sign-out and removes your profile from the server. If that is unconfirmed, sign out at claude.ai. |
| Antigravity | Where the server's owner turned the [plugin](providers.md#antigravity-plugin) on, an adult reader first agrees to what Google keeps, then signs in with Google and pastes the code. It answers on the server with that reader's own plan. The live checks are [still to do](qualification.md#antigravity-plugin). | **Sign out** runs Antigravity's own sign-out and deletes your folder on the server. To end access fully, remove Antigravity in [Google Account connections](https://myaccount.google.com/connections). |

## Understand your settings

**Default model** shows the effective default and where it runs. Tap it to change the model. **By feature** lists exceptions. Each feature says which account answers and why: you chose it for this feature, it is your default, or it was picked automatically. **Reset** takes your choice for that feature away. A favorite has no effect on automatic selection until you turn on **Use favorites for Automatic**.

The first of these that applies decides what answers:

1. A book you keep private is never sent to AI, whatever you chose.
2. The account you chose for this chat or feature.
3. The account you chose as your default.
4. **Automatic**, which takes the account you used last and goes on to the next connected one.

An account you chose is never replaced by another one, because another plan could pay. If it was disconnected, signed out or removed, WordPerch keeps your choice, sends nothing and says so: "Claude isn't connected any more. Nothing was sent." **Choose another** picks a different account and **Reset** goes back to the choice before it, or to Automatic. A chat has only **Choose another**. An account that is still starting or being checked isn't missing, and WordPerch waits for it. Live voice follows the same rule and says it aloud, and a TV asks you to choose on your phone. Your choices are kept on the server, so every device you sign in on shows the same ones.

**Requests and costs**, called **Recent activity** on wider screens, shows the last 20 study requests from the past 30 days. A count marked **unconfirmed** means WordPerch lost the outcome. It does not tell you whether a provider deducted credits. For a ChatGPT request, open **Manage usage** before trying again.

TV shows the default, available server models and source-only reading. Use your phone or computer for settings and account changes. Personal credentials and recent requests stay off the TV.

Signing out of WordPerch leaves these accounts connected on the server. Disconnect them first if you want their access to end.
