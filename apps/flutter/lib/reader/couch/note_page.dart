import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/answer_steps.dart';
import '../../domain/note_facts.dart';
import '../../domain/study_entry.dart';
import '../../kit.dart';
import '../../ui/couch/button.dart';
import '../chat/answer_text.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../notes/placed.dart';
import 'jacket.dart';
import 'panes.dart';
import 'rows.dart';

class CouchNotePage extends StatefulWidget {
  const CouchNotePage(
    this.session,
    this.note, {
    required this.visit,
    super.key,
  });
  final LibrarySession session;
  final NoteFacts note;
  final Future<bool> Function() visit;

  @override
  State<CouchNotePage> createState() => _CouchNotePageState();
}

class _CouchNotePageState extends State<CouchNotePage> {
  bool _opening = false;

  NoteFacts get note => widget.note;
  bool get _inBook {
    final href = note.note['href'] as String? ?? '';
    final at = href.lastIndexOf('#');
    return at > 0 &&
        note.quote.trim().isNotEmpty &&
        !note.elsewhere &&
        int.tryParse(href.substring(at + 1)) != null;
  }

  Future<void> _open() async {
    if (_opening) return;
    _opening = true;
    final opened = await widget.visit();
    _opening = false;
    if (!opened && mounted) toast(context, context.words.pagesPassageAway);
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final body = noteText(note.body).trim();
    return CouchSheet(
      widget.session,
      book: note.note['bookId'] as String?,
      title: note.book,
      child: SafeArea(
        child: Center(
          child: SizedBox(
            width: 1300,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: ReadStep.inset,
                  ),
                  child: text(
                    [
                      note.book,
                      note.placeIn(context.words),
                    ].where((part) => part.isNotEmpty).join('  ·  '),
                    CouchText.body,
                    color: muted,
                    lines: 1,
                  ),
                ),
                if (note.elsewhere)
                  Padding(
                    padding: const EdgeInsets.fromLTRB(
                      ReadStep.inset,
                      8,
                      ReadStep.inset,
                      0,
                    ),
                    child: text(
                      words.notesAnchoredElsewhere,
                      CouchText.small,
                      color: muted,
                    ),
                  ),
                gap(20),
                Expanded(
                  child: Center(
                    child: SingleChildScrollView(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          if (note.quote.trim().isNotEmpty)
                            ReadStep(
                              text(
                                note.quote.trim(),
                                CouchText.head,
                                book: true,
                                height: 1.42,
                              ),
                            ),
                          if (body.isNotEmpty) ...[
                            gap(12),
                            for (final step in answerSteps(body))
                              ReadStep(AnswerText(step, CouchText.name)),
                          ],
                        ],
                      ),
                    ),
                  ),
                ),
                gap(24),
                Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: ReadStep.inset,
                  ),
                  child: Row(
                    spacing: 20,
                    children: [
                      if (_inBook)
                        CouchButton(
                          words.couchOpenInBook,
                          Icons.menu_book,
                          () => unawaited(_open()),
                          first: true,
                        ),
                    ],
                  ),
                ),
                gap(20),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
