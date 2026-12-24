import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../composer/chips.dart';
import '../composer/desk.dart';
import '../i18n/language.dart';
import 'look.dart';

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
    return AnimatedSize(
      duration: motion(context, 300),
      curve: const Cubic(.32, .72, 0, 1),
      alignment: Alignment.topLeft,
      child: shown
          ? Padding(
              padding: const EdgeInsets.only(top: 10, bottom: 6),
              child: Row(
                spacing: 14,
                children: [
                  CoverThumb(desk.session, book, 58),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        line,
                        Transform.translate(
                          offset: const Offset(0, -9),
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
              ),
            )
          : line,
    );
  }
}
