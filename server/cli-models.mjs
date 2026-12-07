// Optional account-aware discovery for CLIs that expose their picker through an SDK.
import {readFileSync} from 'node:fs'

const [provider, executable, modelId] = process.argv.slice(2)

if (provider === 'copilot') {
  const {CopilotClient} = await import('@github/copilot-sdk')
  const client = new CopilotClient({cliPath: executable, mode: 'empty', baseDirectory:process.env.COPILOT_HOME ?? process.cwd()})
  await client.start()
  try {
    if (modelId === undefined) {
      console.log(JSON.stringify((await client.listModels()).map(model => model.id)))
    } else {
      const session = await client.createSession({
        model: modelId === 'default' ? undefined : modelId,
        availableTools: [],
        onPermissionRequest: () => ({kind:'denied-by-rules'}),
      })
      try {
        const answer = await session.sendAndWait({prompt:readFileSync(0,'utf8')},95000)
        if (!answer?.data.content) throw new Error('Copilot returned no answer')
        console.log(answer.data.content)
      } finally {
        await session.disconnect()
        await client.deleteSession(session.sessionId).catch(() => {})
      }
    }
  } catch (error) {
    console.error(error instanceof Error ? error.message : 'Copilot request failed')
    process.exitCode = 1
  } finally {
    await client.stop()
  }
} else if (provider === 'claude') {
  const {query} = await import('@anthropic-ai/claude-agent-sdk')
  const session = query({
    prompt: (async function* () {})(),
    options: {pathToClaudeCodeExecutable: executable, tools: [], settingSources: [], persistSession: false},
  })
  try {
    console.log(JSON.stringify((await session.supportedModels()).flatMap(model => [model.value, model.resolvedModel].filter(Boolean))))
  } finally {
    session.close()
  }
} else {
  process.exitCode = 2
}
