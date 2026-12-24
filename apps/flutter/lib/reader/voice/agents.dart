import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../i18n/language.dart';
import 'conversation.dart';
import 'status.dart';

class AgentLine extends StatelessWidget {
  const AgentLine(this.talk, this.output, {this.options, super.key});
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
            child: text(
              outcome,
              14,
              align: TextAlign.center,
              phone: PhoneText.second,
            ),
          ),
        text(
          '${talk.account} · $output',
          13,
          color: muted,
          align: TextAlign.center,
        ),
        AgentPlace(talk, options),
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
