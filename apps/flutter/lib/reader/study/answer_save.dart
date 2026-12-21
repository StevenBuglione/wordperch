import 'package:material_ui/material_ui.dart';

import '../../domain/book_answer.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';

class AnswerSave extends StatefulWidget {
  const AnswerSave(
    this.session,
    this.book,
    this.answer,
    this.body, {
    this.card = false,
    super.key,
  });
  final LibrarySession session;
  final String book;
  final String? body;
  final BookAnswer answer;
  final bool card;
  @override
  State<AnswerSave> createState() => _AnswerSaveState();
}

class _AnswerSaveState extends State<AnswerSave> {
  bool busy = false;
  @override
  Widget build(BuildContext context) {
    final session = widget.session;
    if (session.api.isDisplay ||
        displayOf(context).couch ||
        widget.body == null) {
      return const SizedBox.shrink();
    }
    final entry = widget.answer.annotation(widget.body!);
    if (entry == null) return const SizedBox.shrink();
    final w = context.words;
    final saved = session.answerSaves.saved(widget.book, entry);
    final label = widget.card
        ? (saved ? w.notesFlashcardSaved : w.notesMakeFlashcard)
        : (saved ? w.studySavedToNotebook : w.studySaveToNotebook);
    return TextButton.icon(
      style: TextButton.styleFrom(
        minimumSize: const Size(44, 44),
        visualDensity: VisualDensity.standard,
      ),
      icon: WpGlyph(
        saved
            ? Icons.check
            : widget.card
            ? Icons.add
            : Icons.bookmark_outline,
      ),
      label: Text(busy ? w.commonSaving : label),
      onPressed: busy || saved
          ? null
          : () async {
              setState(() => busy = true);
              try {
                if (await session.answerSaves.save(widget.book, entry)) {
                  session.refresh();
                }
              } on Object catch (e) {
                if (context.mounted) toast(context, humanError(e));
              } finally {
                if (mounted) setState(() => busy = false);
              }
            },
    );
  }
}
