# MCP server

VRCX-0 includes an [MCP](https://modelcontextprotocol.io) server, so AI tools
such as Claude, ChatGPT/Codex, Cursor, VS Code, LM Studio, Cherry Studio, and
opencode can answer questions from your local VRChat history: who you play with
most, where you met someone, when your friends are usually online.

The data stays in VRCX-0's local database. The AI tool only sees what it asks
for, through the tools listed below.

## Turn it on

1. Open **Settings → AI → MCP Server** and turn on **Enable MCP
   server**.
2. Click **Connect**, pick your AI tool, and follow its steps. Cherry Studio,
   Cursor, VS Code, and LM Studio can be added with one click; for the others,
   VRCX-0 shows a config with your token already filled in.

While VRCX-0 is running, the server listens on `http://127.0.0.1:8798/mcp`
and accepts connections from this computer only, unless you turn on **Allow LAN connections**. Every request
needs the access token shown in the settings.

## Manual setup

Replace `<token>` with the access token from the settings.

Claude Code:

```bash
claude mcp add --transport http vrcx-0 http://127.0.0.1:8798/mcp --header "Authorization: Bearer <token>"
```

Codex (`~/.codex/config.toml`, shared by the Codex CLI, IDE extension, and
ChatGPT desktop app):

```toml
[mcp_servers.vrcx-0]
url = "http://127.0.0.1:8798/mcp"
http_headers = { "Authorization" = "Bearer <token>" }
```

Any client that supports Streamable HTTP:

```json
{
    "mcpServers": {
        "vrcx-0": {
            "url": "http://127.0.0.1:8798/mcp",
            "headers": {
                "Authorization": "Bearer <token>"
            }
        }
    }
}
```

Claude Desktop connects through `mcp-remote` and needs Node.js; copy its config
from the **Connect** dialog.

## What you can ask

- "Who did I play with most this month?"
- "Which friends am I drifting away from?"
- "When is Alice usually online?"
- "Where did I first meet Bob, and who else was there?"
- "Who was that person I kept running into at The Black Cat last week?"
- "Summarize my VRChat week."
- "Find my screenshots from the Japanese shrine world."

## Tools

| Area               | Tools                                                                                                                                                                                                                    |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Social insights    | `get_copresence_summary`, `get_fading_friends`, `get_friend_circles`, `get_companions_of`, `get_social_graph`, `refresh_mutual_graph`, `summarize_social_period`, `get_best_time_to_play`, `get_friend_activity_pattern` |
| History            | `recall_encounter`, `get_visit_timeline`, `search_friend_feed`, `get_friend_log`, `get_friend_changes`, `get_invite_history`, `search_worlds_visited`                                                                    |
| Your own activity  | `get_my_activity`, `get_activity_timeline`, `get_activity_streaks`                                                                                                                                                       |
| Friends and worlds | `find_user`, `get_online_friends`, `get_friend_profile`, `get_friend_note`, `get_world_profile`                                                                                                                          |
| Screenshots        | `search_screenshots`, `summarize_screenshots`                                                                                                                                                                            |
| Favorites          | `get_favorites`, `get_vrchat_favorites`                                                                                                                                                                                  |
| Chatbox            | `get_chatbox`                                                                                                                                                                                                            |
| Changes things     | `set_friend_note`, `favorite_local`, `favorite_move`, `favorite_vrchat`, `send_chatbox_message`, `update_chatbox`, `set_chatbox_afk`                                                                                     |

Tools that change things are marked as such, so your AI tool can ask you before
running them.

- Favorites and friend notes only preview the change by default; the AI has to
  confirm before anything is written.
- Changing favorites on your VRChat account also needs **Allow VRChat account
  writes**, which is off by default and turns itself off each time the server
  starts.
- Chatbox tools take effect immediately, and everyone in your instance can see
  the Chatbox.

## Good to know

- Answers come from what VRCX-0 has recorded on this computer. Times when
  VRCX-0 wasn't running, and private instances you weren't in, aren't covered.
- Client configs contain your token in plain text. Only add them to tools you
  trust. **Rotate token** in the settings makes old configs stop working.
- With **Allow LAN connections** on, traffic is plain HTTP; keep it off on
  networks you don't trust.
