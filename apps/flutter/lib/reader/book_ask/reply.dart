import 'package:material_ui/material_ui.dart';

import '../../data/answer_pins.dart';
import '../../data/api.dart';
import '../../domain/answer_part.dart';
import '../../domain/book_answer.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../study/answer_save.dart';
import '../study/book_evidence.dart';
import 'part_views.dart';

class BookReply extends StatelessWidget {
  const BookReply(
    this.session,
    this.book,
    this.a, {
    required this.read,
    required this.ask,
    required this.pins,
    required this.pin,
    required this.reveal,
    super.key,
  });
  final LibrarySession session;
  final String book;
  final BookAnswer a;
  final AnswerPins? pins;
  final ValueChanged<AnswerPart> pin;
  final ValueChanged<String> ask;
  final ValueChanged<Json> read;
  final VoidCallback? reveal;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final d = displayOf(context);
    final tv = d.couch;
    String trim(String s) => s.replaceFirst(RegExp(r'\?+$'), '').toLowerCase();
    final echo = trim(a.title) == trim(a.question);
    final onlyParts =
        a.parts.isNotEmpty &&
        (a.empty != null || (a.facts.isEmpty && a.moments.isEmpty));
    final note = a.note;
    final label = a.momentsLabel ?? '';
    final last = label.startsWith('His')
        ? w.studyReadHisLastScene
        : label.startsWith('Her')
        ? w.studyReadHerLastScene
        : d.mobile
        ? w.studyLastScene
        : w.studyReadTheLastScene;
    final body = [
      w.studyNoteAsked(a.question, a.title) +
          (a.subtitle == null ? '' : ', ${a.subtitle}'),
      ?a.because,
      for (final fact in a.facts) '· $fact',
    ].join('\n');
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: tv ? 22 : 14,
      children: [
        if (!onlyParts) ...[
          if (!echo) text(a.question, tv ? 30 : 20, book: true, color: muted),
          Semantics(
            header: true,
            liveRegion: true,
            child: text(
              echo ? a.question : a.title,
              tv
                  ? 52
                  : d.mobile
                  ? 28
                  : 38,
              book: true,
              lines: 3,
            ),
          ),
        ],
        if (a.parts.isNotEmpty) AnswerViews(a.parts, pins, pin, ask),
        if (!onlyParts)
          if (a.empty != null)
            Semantics(
              liveRegion: true,
              child: text(a.empty!, tv ? 24 : 16, color: muted, height: 1.4),
            )
          else ...[
            for (final block
                in reveal != null ? [AnswerBlock.recall] : a.layout)
              if (block == AnswerBlock.summary) ...[
                if (a.written || a.facts.isNotEmpty || block == a.layout.first)
                  BookFacts(a),
                if (note != null) ...[
                  text(
                    note['chapter'] == null
                        ? w.studyYourNote
                        : w.studyYourNoteChapter(note['chapter']),
                    tv ? 20 : 13,
                    color: muted,
                  ),
                  text(
                    note['body'] as String,
                    tv ? 22 : 15,
                    book: true,
                    lines: 4,
                    color: muted,
                  ),
                ],
              ] else
                BookEvidence(
                  a,
                  block,
                  read,
                  key: ValueKey(block),
                  reveal: reveal,
                ),
            if (reveal == null) ...[
              if (a.moments.isNotEmpty)
                Wrap(
                  spacing: 10,
                  runSpacing: 10,
                  children: [
                    if (!tv) AnswerSave(session, book, a, body),
                    if (!tv && a.written)
                      AnswerSave(
                        session,
                        book,
                        a,
                        a.card(a.question),
                        card: true,
                      ),
                    action(
                      last,
                      Icons.menu_book,
                      () => read(a.moments.last),
                      tv: tv,
                      primary: tv,
                    ),
                  ],
                ),
              BookSources(a),
            ],
          ],
        if (reveal == null && a.next.isNotEmpty)
          Wrap(
            spacing: 12,
            runSpacing: 12,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              text(w.studyTry, tv ? 23 : 15, bold: true, color: muted),
              for (final q in a.next)
                OutlinedButton(
                  onPressed: () => ask(q),
                  child: text(q, tv ? 23 : 15),
                ),
            ],
          ),
      ],
    );
  }
}
