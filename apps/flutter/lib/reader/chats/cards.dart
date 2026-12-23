import 'package:material_ui/material_ui.dart';

import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../note_review.dart';
import '../notebook_index.dart';

Future<void> reviewBook(
  BuildContext context,
  LibrarySession session,
  String book,
) async {
  final index = NotebookIndex(session.notebook);
  try {
    await index.load(all: true);
    if (!context.mounted) return;
    if (index.error != null || index.more) {
      toast(context, context.words.clientCouldnTLoadYourNotesTryAgain);
      return;
    }
    await showPage<void>(
      context,
      CardRound(session.notebook, index.dueIn(book)),
    );
  } finally {
    index.dispose();
  }
}
