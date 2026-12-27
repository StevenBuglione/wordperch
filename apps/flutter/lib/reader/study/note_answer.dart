import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/book_questions.dart';
import '../../domain/book_answer.dart';
import '../../domain/study_entry.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'answer_save.dart';
import 'book_evidence.dart';
import 'book_lines.dart';
import 'explore.dart';

class NoteAnswer extends StatefulWidget {
  const NoteAnswer(this.session, this.item, this.read, this.close, {super.key});
  final LibrarySession session;
  final Json item;
  final ValueChanged<Json> read;
  final VoidCallback close;
  @override
  State<NoteAnswer> createState() => _NoteAnswerState();
}

class _NoteAnswerState extends State<NoteAnswer> {
  final stop = Completer<void>();
  String get book => widget.item['bookId'] as String;
  Future<BookAnswer> request() => BookQuestions(
    widget.session.api,
    widget.session.reader.id,
    book,
  ).explain(widget.item['id'] as String, shownWords.notesAskPlainly, stop);
  late Future<BookAnswer> pending = request();
  @override
  void dispose() {
    stop.complete();
    super.dispose();
  }

  String front(BuildContext context) {
    final entry = StudyEntry.parse(widget.item['body'] as String? ?? '');
    final title = entry.front.trim().split('\n').first;
    if (title.endsWith('?') && title.length <= 300) return title;
    final quote = (widget.item['quote'] as String).replaceAll(
      RegExp(r'^[“”]+|[“”]+$'),
      '',
    );
    return context.words.notesCardFront(
      quote.length <= 150 ? quote : '${quote.characters.take(150)}…',
    );
  }

  @override
  Widget build(BuildContext context) => FutureBuilder<BookAnswer>(
    future: pending,
    builder: (context, state) {
      final w = context.words;
      final tv = displayOf(context).couch;
      final a = state.data;
      final n = widget.item;
      final size = tv ? 27.0 : 18.0;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: tv ? 22 : 14,
        children: [
          if (state.connectionState != ConnectionState.done) ...[
            text(w.notesReadingPassage, size, color: muted),
            const LinearProgressIndicator(),
          ] else if (a == null) ...[
            text(humanError(state.error!), size),
            action(
              w.commonTryAgain,
              Icons.refresh,
              () => setState(() => pending = request()),
              tv: tv,
            ),
          ] else if (a.empty != null || a.components.isEmpty) ...[
            text(
              a.empty == null
                  ? w.notesExplainUnsupported
                  : w.asWritten
                  ? a.empty!
                  : w.studyHighlightUnread,
              size,
              color: muted,
            ),
            action(w.notesReadPassage, Icons.menu_book, () {
              final anchor = n['href'] as String;
              final i = anchor.lastIndexOf('#');
              final start = int.parse(anchor.substring(i + 1));
              widget.read({
                'href': anchor.substring(0, i),
                'start': start,
                'end': start + (n['quote'] as String).length,
                'quote': n['quote'],
              });
            }, tv: tv),
          ] else ...[
            for (final block in a.layout)
              if (block == AnswerBlock.summary) ...[
                Semantics(
                  header: true,
                  liveRegion: true,
                  child: text(
                    a.written ? w.notesPlainLanguage : w.notesAuthorsWords,
                    tv ? 37 : 25,
                    label: true,
                    weight: FontWeight.w600,
                    phone: PhoneText.heading,
                  ),
                ),
                if (a.written)
                  BookFacts(a)
                else
                  text(w.notesSourceOnly, size, color: muted),
                if (a.written && !tv)
                  AnswerSave(
                    widget.session,
                    book,
                    a,
                    a.card(front(context)),
                    card: true,
                  ),
              ] else if (block != AnswerBlock.recall)
                BookEvidence(
                  a,
                  block,
                  widget.read,
                  key: ValueKey(block),
                  latest: true,
                ),
            BookSources(a),
            if (a.next.isNotEmpty)
              TextButton(
                onPressed: () => exploreQuestion(
                  context,
                  widget.session,
                  book,
                  w.asking(a.next.first),
                ),
                child: text(w.asking(a.next.first), size),
              ),
          ],
          action(w.commonDone, Icons.check, widget.close, tv: tv),
        ],
      );
    },
  );
}
