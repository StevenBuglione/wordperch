import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/answer_steps.dart';
import '../../domain/note_facts.dart';
import '../../domain/study_entry.dart';
import '../../kit.dart';
import '../../speech/dictation.dart';
import '../chat/answer_text.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../tv_note.dart';
import 'panes.dart';
import 'rows.dart';

enum CouchNoteDeed { deleted, added }

class CouchNotePage extends StatefulWidget {
  const CouchNotePage(
    this.session,
    this.note, {
    required this.visit,
    this.speech,
    super.key,
  });
  final LibrarySession session;
  final NoteFacts note;
  final Future<void> Function() visit;
  final Dictation? speech;

  @override
  State<CouchNotePage> createState() => _CouchNotePageState();
}

class _CouchNotePageState extends State<CouchNotePage> {
  late final _speech = widget.speech ?? Dictation();
  bool _hears = false, _opening = false;

  NoteFacts get note => widget.note;
  (String, int)? get _place {
    final href = note.note['href'] as String? ?? '';
    final at = href.lastIndexOf('#');
    if (at <= 0 || note.quote.trim().isEmpty || note.elsewhere) return null;
    final start = int.tryParse(href.substring(at + 1));
    return start == null ? null : (href.substring(0, at), start);
  }

  @override
  void initState() {
    super.initState();
    unawaited(
      _speech.available().then((able) {
        if (mounted && able) setState(() => _hears = true);
      }),
    );
  }

  Future<void> _open() async {
    if (_opening) return;
    _opening = true;
    try {
      await widget.visit();
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      _opening = false;
    }
  }

  Future<void> _speak() async {
    final (href, start) = _place!;
    final said = await showDialog<String>(
      context: context,
      builder: (_) => TvNote(
        widget.session.notebook,
        note.note['bookId'] as String,
        href,
        note.chapter,
        start,
        note.quote,
        speech: _speech,
      ),
    );
    if (said == null || !mounted) return;
    Navigator.pop(context, CouchNoteDeed.added);
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final body = noteText(note.body).trim();
    final place = _place;
    final kept = {'note', 'highlight'}.contains(note.note['kind']);
    return Scaffold(
      body: SafeArea(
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
                      note.location,
                    ].where((part) => part.isNotEmpty).join('  ·  '),
                    CouchText.body,
                    color: muted,
                    lines: 1,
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
                      if (place != null)
                        action(
                          words.couchOpenInBook,
                          Icons.menu_book,
                          () => unawaited(_open()),
                          tv: true,
                          first: true,
                        ),
                      if (_hears && place != null)
                        action(
                          words.couchSpeakNote,
                          Icons.mic_none_rounded,
                          () => unawaited(_speak()),
                          tv: true,
                        ),
                      if (kept)
                        action(
                          words.couchDelete,
                          Icons.delete_outline,
                          () => Navigator.pop(context, CouchNoteDeed.deleted),
                          tv: true,
                          first: place == null,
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
