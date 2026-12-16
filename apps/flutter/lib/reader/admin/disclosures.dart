// The operator disclosures follow the shipping reader. Keep them visible before changing a grant.
const claudeTerms = [
  "Anthropic’s terms. Running Claude in a hosted service may need Anthropic’s Commercial Terms. You run this server, so you decide whether they apply to your own use.",
  "The one-time code. Each reader’s device passes Claude’s sign-in code once to their own sign-in on your server. WordPerch never keeps or reads it.",
  "Plan sign-in only. Console, API key and cloud sign-ins are refused, because only plan sign-in has been reviewed.",
  "Ordinary use. Claude answers one Explain at a time here, with its tools, settings and memory off.",
  "Your trust. Each reader’s Claude sign-in is kept in their own volume on your server. Anyone who controls the server or its backups could read it.",
];
const codexTerms = [
  "Your own ChatGPT plan, through OpenAI’s own Codex program on the server you run: OpenAI documents this for your own headless machine.",
  "Only you can sign in to it here. Other people’s accounts wait for OpenAI’s answer on shared servers.",
  "Explain runs on it in the sandbox, with the passage you chose, and so does the voice below once it’s on. Both count against your plan’s limits.",
  "Your sign-in stays in this server’s encrypted vault. Anyone who controls the server or its backups could use it.",
];
const voiceTerms = [
  "Non-commercial use only. OpenAI’s terms limit ChatGPT voice output to non-commercial use, such as your own reading at home.",
  "The microphone opens only after you tap Talk, for one question at a time, and the reader shows when it’s listening.",
  "No audio is kept. Your speech and the voice pass through your server in memory; your history keeps only when each talk started and ended.",
  "It uses your plan’s Codex allowance, which OpenAI counts by the minute for voice.",
];
const claudeConfirm =
    "I’ve reviewed these, and Anthropic’s terms apply to my own use. Turn on";
const freeTrade =
    "Free models may keep and use what you send to improve their service. Answers can be slower or rate-limited.";
const openNote =
    "OpenCode runs each reader’s requests on your server with a service they connect in Settings → Intelligence. OpenRouter, with their own key, is the first. Free models only is on for every key unless its reader turns it off. Private books are never sent.";
