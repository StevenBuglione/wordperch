import 'package:material_ui/material_ui.dart';

import '../../data/voice_agents.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'conversation.dart';
import 'status.dart';

class AgentLine extends StatelessWidget {
  const AgentLine(
    this.talk,
    this.output, {
    this.options,
    this.brief = false,
    super.key,
  });
  final bool brief;
  final Conversation talk;
  final String output;
  final VoidCallback? options;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final outcome = talk.outcome(w);
    return Column(
      mainAxisSize: MainAxisSize.min,
      spacing: 2,
      children: [
        if (outcome != null)
          Semantics(
            liveRegion: true,
            child: text(outcome, 14, align: TextAlign.center),
          ),
        text(
          '${talk.account} · $output',
          13,
          color: muted,
          align: TextAlign.center,
        ),
        if (!brief) AgentPlace(talk, options),
      ],
    );
  }
}

class AgentPlace extends StatelessWidget {
  const AgentPlace(this.talk, this.options, {super.key});
  final Conversation talk;
  final VoidCallback? options;

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    children: [
      if (talk.goes(context.words) case final goes?)
        text(goes, 13, color: muted, align: TextAlign.center),
      if (options case final open?)
        TextButton(onPressed: open, child: Text(context.words.voiceOptions)),
    ],
  );
}

Future<bool> chooseAgent(BuildContext context, VoiceDesk desk) async =>
    await showPanel<bool>(context, AgentChoices(desk)) ?? false;

class AgentChoices extends StatefulWidget {
  const AgentChoices(this.desk, {super.key});
  final VoiceDesk desk;
  @override
  State<AgentChoices> createState() => _AgentsState();
}

class _AgentsState extends State<AgentChoices> {
  late Future<VoiceAgents> found = widget.desk.refresh();
  final picked = <String, String?>{};
  String? message;
  bool busy = false;

  Future<void> change(
    VoiceAgentInfo agent, {
    required bool allowed,
    bool talk = false,
  }) async {
    if (busy) return;
    setState(() {
      busy = true;
      message = null;
    });
    try {
      final now = await widget.desk.change(
        agent,
        allowed: allowed,
        voice: allowed ? voiceOf(agent) : null,
      );
      if (!mounted) return;
      if (talk) {
        Navigator.pop(context, true);
        return;
      }
      setState(() => found = Future.value(now));
    } on Object catch (e) {
      if (!mounted) return;
      setState(() {
        message = humanError(e);
        found = widget.desk.refresh();
      });
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  String? voiceOf(VoiceAgentInfo agent) =>
      picked.containsKey(agent.id) ? picked[agent.id] : agent.voice;

  Widget voice(VoiceAgentInfo agent, String? id, String name, String? tag) {
    final chosen = voiceOf(agent) == id;
    return Semantics(
      checked: chosen,
      child: Press(
        name,
        () => setState(() => picked[agent.id] = id),
        Container(
          constraints: const BoxConstraints(minHeight: 44),
          padding: const EdgeInsets.symmetric(vertical: 4),
          child: Row(
            spacing: 8,
            children: [
              SizedBox.square(
                dimension: 19,
                child: chosen ? const WpGlyph(Icons.check, size: 19) : null,
              ),
              Expanded(child: text(name, 16)),
              if (tag != null) text(tag, 14, color: muted),
            ],
          ),
        ),
        radius: 14,
      ),
    );
  }

  Widget entry(VoiceAgentInfo agent) {
    final w = context.words;
    Widget note(String line) => text(line, 14, color: muted, height: 1.35);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 6,
      children: [
        text(agent.name_, 18, bold: true),
        if (agent.problem != null)
          note(agent.reason ?? w.studyVoiceAccountDenied(agent.name_))
        else ...[
          note(w.voiceGoes(agent.destination)),
          if (agent.allowed == false) ...[
            if (agent.kept case final kept?) note(w.voiceKept(kept)),
            if (agent.paidBy == PluginPayer.owner)
              note(w.listenServerPaidOwner),
            if (agent.paidBy == PluginPayer.reader) note(w.voicePaidReader),
            note(w.voiceNeverKept),
          ],
          if (agent.actions.contains('bookmark')) note(w.voiceBookmarks),
          if (agent.voices.isNotEmpty) ...[
            voice(agent, null, w.voiceOwn, null),
            for (final one in agent.voices)
              voice(agent, one.id, one.name_, one.language),
          ],
          const SizedBox(height: 4),
          action(
            agent.allowed == false ? w.voiceAllow : w.voiceUse(agent.name_),
            Icons.record_voice_over_outlined,
            () => change(agent, allowed: true, talk: true),
            primary: true,
          ),
          if (agent.allowed == true)
            TextButton(
              onPressed: () => change(agent, allowed: false),
              child: Text(w.voiceStopSending(agent.destination)),
            ),
        ],
      ],
    );
  }

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: 14,
    children: [
      text(context.words.voiceOptions, 23, tracking: -.6, bold: true),
      if (message case final words?)
        Semantics(liveRegion: true, child: text(words, 15)),
      Pending(
        found,
        (offer) => AbsorbPointer(
          absorbing: busy,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: 24,
            children: [for (final agent in offer.agents) entry(agent)],
          ),
        ),
        retry: () => setState(() => found = widget.desk.refresh()),
      ),
    ],
  );
}
