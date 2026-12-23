# Connect an AI app to WordPerch

An AI app that speaks the Model Context Protocol (MCP) can look up your books, notes, highlights, study cards and reading progress in WordPerch. With your permission, it can also add notes and bookmarks, keep your collections and start a quiz for you. It sees only what you can see, and it quotes only what you've already read. The [decision record](mcp.md) has the details.

## Make a token

1. In WordPerch, open **Settings → Library and server → AI agents**. The page appears on phones, tablets and the web. If it's missing, your server's owner has turned AI off for you.
2. Copy the **MCP address**. It is your server's address followed by `/mcp`, for example `https://books.example.com/mcp`.
3. Name the agent, for example *Desk assistant*. Turn on **Allow changes** only if it should add notes and bookmarks, change your collections or start quizzes. You can change this later.
4. Select **Make token** and copy the token, which starts with `wpa_`. It's shown once. If you lose it, revoke it and make another.

Each app gets its own token. The AI agents page lists what each one quoted and changed, and **Revoke** stops it at its next call.

The app connects to your server from wherever it runs. A desktop app on your home network, or on your tailnet if you reach WordPerch over Tailscale, can reach a server that's only there. A web-based AI service would need your server on the internet. Think carefully before you do that.

## Claude Desktop

Claude Desktop starts local MCP servers from its configuration file. To reach WordPerch over HTTP with a token, use a small bridge such as [`mcp-remote`](https://www.npmjs.com/package/mcp-remote). It's a third-party package that runs with Node.js.

1. Open Claude Desktop's settings, choose **Developer**, then **Edit Config**. This opens `claude_desktop_config.json`.
2. Add WordPerch under `mcpServers`, with your address and token:

   ```json
   {
     "mcpServers": {
       "wordperch": {
         "command": "npx",
         "args": ["-y", "mcp-remote", "https://books.example.com/mcp", "--header", "Authorization:${WORDPERCH_AUTH}"],
         "env": { "WORDPERCH_AUTH": "Bearer wpa_your_token_here" }
       }
     }
   }
   ```

   The token goes in `env`, not in the arguments, so spaces in the header survive on every system.
3. Quit and reopen Claude Desktop. WordPerch's tools appear in the tools menu. Try *"What am I reading in WordPerch?"*

## Other apps

Any MCP client that supports **Streamable HTTP** with custom headers can connect directly. Give it:

- **URL:** your MCP address, for example `https://books.example.com/mcp`.
- **Header:** `Authorization: Bearer wpa_…`

For example, in an editor that reads an `mcp.json` with `servers`:

```json
{
  "servers": {
    "wordperch": {
      "type": "http",
      "url": "https://books.example.com/mcp",
      "headers": { "Authorization": "Bearer ${input:wordperch-token}" }
    }
  },
  "inputs": [{ "id": "wordperch-token", "type": "promptString", "description": "WordPerch agent token", "password": true }]
}
```

Clients that support only stdio can use the same `mcp-remote` bridge as Claude Desktop. Clients that support only OAuth sign-in can't connect yet.

## What an agent can do

| Tool | What it does |
| --- | --- |
| `search_library` | Finds books by title, series or writer, or lists what you're reading, haven't started or finished |
| `get_book`, `get_reading_position` | A book's details, your progress, and how far your reading reaches |
| `list_notes`, `get_note`, `list_highlights` | Your notes and highlights |
| `get_study_cards` | Your study cards, soonest due first |
| `get_passage` | A short passage from what you've read |
| `recap` | What it needs to write you a recap of the chapters you've read |
| `list_shelves`, `get_shelf` | Your own shelves and collections, and the books on them |
| `create_note`, `add_bookmark` | With Allow changes on: a note or bookmark on what you've read |
| `create_collection`, `add_to_collection`, `remove_from_collection` | With Allow changes on: makes a collection, and puts books in or takes them out |
| `start_study_session` | With Allow changes on: starts a quiz that you answer in WordPerch |

A note an agent adds says so in your notebook: *Added by* and the name you gave its token.

An agent never uses the AI accounts set up in WordPerch. Recaps come from the agent's own AI, and quizzes from the book itself.

An agent can't read past your place, and it can quote at most 2,000 characters at a time and 12,000 characters of a book a day. A book you keep private from AI doesn't exist for agents: they can't find it, and they learn nothing about it, not even its title. They can take a book out of a collection when you allow changes. They can't delete or change your notes, highlights or shelves, or see shelves other readers share with you.

## If it doesn't connect

- **401:** the token is wrong or revoked. Make a new one.
- **403:** your server's owner has turned AI off for you, or a web page on another site made the request.
- **404:** the address is missing `/mcp`, or your server uses a base path, such as `https://example.com/books/mcp`. Copy the address from the AI agents page.
- **Behind a sign-in proxy:** the proxy must let `/mcp` through with its `Authorization` header, as for [reading apps](opds.md#behind-a-login-proxy).
