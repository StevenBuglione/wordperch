import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/catalog.dart';
import '../asking_page.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';

Future<void> exploreQuestion(
  BuildContext context,
  LibrarySession session,
  String bookId,
  String prompt,
) async {
  try {
    final book = CatalogBook.fromJson(
      (await session.catalog.details(bookId))['book'] as Json,
    );
    if (context.mounted && book.id == bookId) {
      await showPage<void>(
        context,
        askingPage(
          context,
          session,
          context.words.studyAsk,
          book: book,
          question: prompt,
        ),
        overAll: true,
      );
    }
  } on Object catch (e) {
    if (context.mounted) toast(context, humanError(e));
  }
}
