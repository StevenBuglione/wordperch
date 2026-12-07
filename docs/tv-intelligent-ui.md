# Wordperch Intelligent UI on TV

The TV is the visual workspace for the Wordperch session already running on the glasses. Jeff hears and speaks through the G2 flow. The TV remote moves focus, opens sources, steps through a visual, and saves it. The phone supports longer reading and editing. All three should refer to the same book edition, passage, and open artifact.

## Findings from the current experience

| Step | What happens | Design consequence |
| --- | --- | --- |
| Ask the G2 for an illustration | The original TV protocol publishes the final scene after the image tool returns. | Silence on the TV makes a successfully accepted voice command look missed. |
| Wait on the TV | Library or the previous board stays visible. | Put a small, readable progress panel above the current screen. Leave D-pad focus where it is and use real stages with no percentage estimate. |
| Receive the result | The old image page gives the title, source-style subtitle, two actions, a full-width reply, and an image framed inside a second panel. | Place the image first in the visual hierarchy. Use a quiet type label, deliberate surround, and one obvious save action. Use the reply strip only when it conveys new information. |
| Draft a note from a passage | The assistant keeps the working draft inside the active session. It can polish a dictation once and save the approved text through the existing note store. | Let follow-ups update a persistent draft artifact. A save prompt or the last chat reply is insufficient to recover the draft across devices or after a session closes. |

The hardware captures from the private pilot remain local. The public TV design references are in [the redesign plan](tv-redesign/implementation-plan.md).

The screenshots establish hierarchy, truncation, and visual state. Low-vision readability, screen-reader announcements, and motion comfort still need direct device checks.

## What to take from the references

- [OpenAI Intelligent UI](https://openai.com/index/gpt-6-for-everyone/) composes a response out of text, visuals and controls suited to the question. Its bicycle example lets the reader select a subsystem while preserving the diagram.
- [CopilotKit OpenIntelligentUI](https://github.com/CopilotKit/OpenIntelligentUI) makes the visualization choice explicit. Its examples route basic layouts and rich visualizations to different renderers. Wordperch can reuse the routing idea with its existing Codex or configured model. The reference demo has its own provider requirements.
- [Thesys Open Intelligent UI](https://github.com/thesysdev/open-intelligent-ui) streams a model-created composition from a checked component library. Use its catalog, validation and benchmark patterns to develop Wordperch components. [A2UI](https://github.com/a2ui-project/a2ui) provides the closest protocol reference for native screens and [Compose](https://developer.android.com/develop/ui/compose/agentic) has a renderer to evaluate against TV focus requirements.
- [Vercel AI SDK tools](https://ai-sdk.dev/docs/ai-sdk-ui/chatbot-tool-usage) give a tool call an identity and update it as input, progress and output arrive. Its [resume design](https://ai-sdk.dev/docs/ai-sdk-ui/chatbot-resume-streams) also separates an active job from the connection currently observing it.
- [ChatGPT Canvas](https://openai.com/index/introducing-canvas/) and [Claude Artifacts](https://support.claude.com/en/articles/17153992-what-are-artifacts-and-how-do-i-use-them) make the draft or visual an object a person can open, edit and revisit. Wordperch already has an equivalent destination for committed notes in Obsidian.

## One complete flow

1. **Start from the book.** A reader pauses on the G2 and says “Jeff, make a note about why the narrator is unreliable, and put it on the TV.” The session hands over its exact edition, chapter, reading anchor, quotation, and active selections. Any user-selected scope stays visible.
2. **Show progress.** The TV shows the request as soon as the gateway accepts it. A text answer can stay a small response. A larger request opens the appropriate visual when ready. Image stages are preparation, generation, and ready or failed. The same ID ties the panel to the eventual result.
3. **Give the draft a place to live.** The note opens with title, draft, and source. “Make the second point shorter” applies a targeted edit to the active draft. “Show me the evidence” highlights the linked passage. Claims the passage contradicts are offered as suggestions with exact quotes. The original dictation remains available.
4. **Keep each control in context.** D-pad Right can open the source or next step, and Back restores the originating selection. The phone can edit longer text with the same draft revision. A remote selection updates what Jeff knows is focused. “Compare them” or “open the second one” resolves against the visible artifact and recent conversation. Ambiguity produces one question with selectable choices.
5. **Commit with one explicit save.** “Save this note” commits the current revision to a single Markdown note in Obsidian. A board can link back to that note and its passage. Use the existing operation IDs and revision checks to preserve offline queues and protect concurrent Obsidian edits. Show whether the note is saved on the phone, waiting to sync, or present in the vault. Existing hourly Synology snapshots include the vault and database.

## Implementation sequence

1. **Image progress and visual hierarchy.** The current change publishes a separate activity snapshot on the existing TV display endpoint, before image planning for explicit requests and before tool execution for model-selected requests. It handles failure in place, keeps navigation available, and leaves Codex image generation on the same authenticated profile. The first pass renders status stages. Partial image frames depend on the provider protocol, and the existing Codex subscription integration exposes the finished image.
2. **Shared drafts and revision history.** Add gateway-backed draft identity, source anchor, original dictation, revision, and controlled actions for changing a section, previewing evidence and committing. Persist locally when offline. On reconnection merge using the existing note scope and surface competing edits. Keep conversation history navigable from a draft without copying the entire chat into every note.
3. **Compose interactive answers.** Start with a small catalog of image, passage, draft, comparison, timeline, family tree and walkthrough components. Validate the component tree and actions server-side. Compose renders using Wordperch's own typography, palette and focus rules. Keep the shell and navigation stable. Extend the catalog only when a representative user task needs the new component.
4. **Resume and recover across devices.** Persist active IDs and latest artifact revisions in SQLite alongside boards. Track display acknowledgments and distinguish requests received, running, displayed and saved. Retain progress through an app reconnect, and surface an interrupted job if the gateway restarts. Test voice paraphrases, D-pad focus, provider errors, retry collisions, locked-phone voice limits, offline notes, and an Obsidian conflict.

## Sony verification

TV 0.1.1 was installed on the Sony. A live gateway request displayed the preparation panel by the two-second capture, then updated to the named generation stage with D-pad focus still on the open source. The finished Codex image opened in Boards. The saved note toggled between its text and its stored quotation. The backend tests cover early progress, matching activity and board identity, concurrent image requests, failure feedback, and snapshot initialization.

## Visual direction

Keep Kavita's cover-first library and recognizable left navigation. Use restrained lighting and contrast around large visuals, consistent single-line labels, familiar typography from Wordperch, and generous line lengths for readable notes. Avoid a grid of equal-weight cards for focused work. The artifact should have one visual priority and a clear return path. Give awaiting, ready, error and save states distinct text as well as color. Test focus and text at sofa distance on the Sony.
