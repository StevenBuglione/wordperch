import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/navigation.dart';
import '../../app/destination.dart';
import '../../kit.dart';
import '../../presets.dart';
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
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (attachments.isNotEmpty)
          action(
            '${attachments.length} sources',
            Icons.attach_file,
            () => context.read<AppNavigation>().go(Destination.compose),
            flat: true,
          ),
        ValueListenableBuilder(
          valueListenable: draft,
          builder: (context, value, _) {
            final typed = draft.text.trim().isNotEmpty;
            return Container(
              constraints: const BoxConstraints(maxWidth: 720),
              padding: const EdgeInsets.symmetric(horizontal: 5, vertical: 3),
              decoration: pane(
                fill: const Color(0xee1c1c20),
                line: Colors.white24,
              ),
              child: Row(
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
            );
          },
        ),
      ],
    );
  }
}
