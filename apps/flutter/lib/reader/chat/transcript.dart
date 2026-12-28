import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/chat_answer.dart';
import '../../kit.dart';
import '../ask_controller.dart';
import '../i18n/language.dart';
import 'answer_text.dart';
import 'chat_words.dart';
import 'message.dart';

class Transcript extends StatelessWidget {
  const Transcript(this.chat, this.ask, {super.key});
  final AskController chat;
  final ValueChanged<String> ask;
  @override
  Widget build(BuildContext context) {
    final portrait = false;
    final live = chat.thread?['liveTask'] as String?;
    final follow = live != null
        ? null
        : chat.messages.where((m) => m['role'] == 'assistant').lastOrNull;
    final prompts = follow == null ? <String>[] : suggestions(follow);
    Widget choices() => Wrap(
      spacing: 16,
      runSpacing: 8,
      children: [
        for (final q in prompts)
          Press(
            q,
            () => ask(q),
            Container(
              decoration: pane(),
              padding: const EdgeInsets.symmetric(horizontal: 28, vertical: 14),
              child: text(q, 26, lines: 1, bold: true, phone: PhoneText.note),
            ),
          ),
      ],
    );
    final count = chat.messages.length + (live == null ? 0 : 1);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Expanded(
          child: Align(
            alignment: Alignment.topCenter,
            child: ListView.builder(
              shrinkWrap: portrait,
              keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
              reverse: true,
              padding: const EdgeInsets.symmetric(vertical: 12),
              itemCount: count,
              itemBuilder: (_, i) {
                final at = count - 1 - i;
                if (at == chat.messages.length) {
                  return _PendingAnswer(
                    chat,
                    live!,
                    key: ValueKey('pending-$live'),
                  );
                }
                final message = chat.messages[at];
                final previous = live == null
                    ? questionBefore(chat.messages, at)
                    : null;
                return Padding(
                  key: ValueKey(message['id']),
                  padding: EdgeInsets.only(bottom: i == 0 ? 0 : 28),
                  child: message['role'] == 'reader'
                      ? ReaderTurn(message)
                      : Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          spacing: 10,
                          children: [
                            AssistantTurn(
                              message,
                              chat.feed?.state.tasks[message['task']],
                              retry: previous == null
                                  ? null
                                  : () => ask(previous),
                            ),
                          ],
                        ),
                );
              },
            ),
          ),
        ),
        if (prompts.isNotEmpty)
          Padding(padding: const EdgeInsets.only(bottom: 16), child: choices()),
      ],
    );
  }
}

class _PendingAnswer extends StatefulWidget {
  const _PendingAnswer(this.chat, this.id, {super.key});
  final String id;
  final AskController chat;
  @override
  State<_PendingAnswer> createState() => _PendingAnswerState();
}

class _PendingAnswerState extends State<_PendingAnswer> {
  late final Timer timer;
  @override
  void initState() {
    super.initState();
    timer = Timer.periodic(const Duration(seconds: 1), (_) => setState(() {}));
  }

  @override
  void dispose() {
    timer.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final feed = widget.chat.feed;
    return ListenableBuilder(
      listenable: feed ?? widget.chat,
      builder: (c, _) {
        final task = feed?.state.tasks[widget.id];
        final body = feed?.state.answer(widget.id) ?? '';
        final status = task == null
            ? null
            : stepsLine(c.words, task, DateTime.now().millisecondsSinceEpoch);
        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 16,
          children: [
            StepsLine(status ?? c.words.aiStarting),
            if (body.isNotEmpty) AnswerText(body, 32, arriving: true),
          ],
        );
      },
    );
  }
}
