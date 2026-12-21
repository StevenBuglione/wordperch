import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../app/navigation.dart';
import '../accounts/profile.dart';
import 'conversations.dart';

class Composer extends StatelessWidget {
  const Composer(
    this.d,
    this.draft,
    this.add,
    this.models,
    this.voice,
    this.send,
    this.answered, {
    super.key,
  });
  final Display d;
  final TextEditingController draft;
  final VoidCallback add, models, voice;
  final ValueChanged<String> send;
  final bool answered;
  @override
  Widget build(BuildContext context) {
    final data = context.read<AppNavigation>().data;
    final newline = context.select<Profile, bool>((p) => p.on('newline'));
    final attachments = context.watch<Conversations>().attachments;
    return ValueListenableBuilder(
      valueListenable: draft,
      builder: (context, value, _) {
        final typed = draft.text.trim().isNotEmpty;
        return Container(
          constraints: const BoxConstraints(maxWidth: 720),
          padding: const EdgeInsets.symmetric(horizontal: 5, vertical: 3),
          decoration: pane(fill: const Color(0xee1c1c20), line: Colors.white24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (attachments.isNotEmpty) _Sources(attachments),
              Row(
                children: [
                  circle('Add context', Icons.add, add, flat: true),
                  Expanded(
                    child: TextField(
                      controller: draft,

                      onSubmitted: newline ? null : send,
                      maxLines: newline ? 4 : 1,
                      minLines: 1,
                      style: type(17),
                      textInputAction: newline
                          ? TextInputAction.newline
                          : TextInputAction.send,
                      decoration: InputDecoration(
                        isDense: true,
                        border: InputBorder.none,
                        hintText: answered
                            ? d.mobile
                                  ? 'Reply'
                                  : 'Ask a follow-up'
                            : 'Ask anything',
                        hintStyle: type(17, color: muted),
                      ),
                    ),
                  ),
                  if (!d.mobile)
                    action(data.model, null, models, flat: true, arrow: true),
                  circle(
                    'Voice sample',
                    Icons.mic_none_rounded,
                    voice,
                    flat: true,
                  ),
                  circle(
                    typed ? 'Send' : 'Start voice',
                    typed ? Icons.arrow_upward : Icons.graphic_eq,
                    typed ? () => send(draft.text) : voice,
                    primary: true,
                    size: 42,
                  ),
                ],
              ),
            ],
          ),
        );
      },
    );
  }
}

class _Sources extends StatelessWidget {
  const _Sources(this.items);
  final Set<String> items;

  @override
  Widget build(BuildContext context) => SingleChildScrollView(
    scrollDirection: Axis.horizontal,
    padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 4),
    child: Row(
      children: [
        for (final item in items)
          Container(
            margin: const EdgeInsets.only(right: 6),
            padding: const EdgeInsets.only(left: 12),
            decoration: pane(),
            child: Row(
              children: [
                ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 210),
                  child: text(item, 14, lines: 1),
                ),
                circle('Remove $item', Icons.close, () {
                  final store = context.read<Conversations>();
                  if (store.attachments.contains(item)) store.attach(item);
                }, flat: true),
              ],
            ),
          ),
      ],
    ),
  );
}
