import 'package:material_ui/material_ui.dart';

import '../composer/chips.dart';
import '../composer/desk.dart';
import '../i18n/language.dart';
import 'look.dart';
import 'resizes.dart';

class WaitingScope extends StatelessWidget {
  const WaitingScope(this.desk, this.line, {required this.waiting, super.key});
  final ChatDesk desk;
  final Widget line;
  final bool waiting;

  @override
  Widget build(BuildContext context) {
    final title = desk.bookTitle;
    final book = desk.chat.thread?['book'] as String? ?? desk.chat.book?.id;
    final chapter = desk.chapter;
    final shown = waiting && title != null && book != null;
    return Resizes(
      curve: const Cubic(.32, .72, 0, 1),
      shown
          ? Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                line,
                Padding(
                  padding: const EdgeInsets.only(bottom: 10),
                  child: Row(
                    spacing: 10,
                    children: [
                      CoverThumb(desk.session, book, 36),
                      Expanded(
                        child: Text(
                          chapter == null
                              ? title
                              : context.words.answerScope(title, chapter),
                          style: AnswerType.of(context).label,
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            )
          : line,
    );
  }
}
