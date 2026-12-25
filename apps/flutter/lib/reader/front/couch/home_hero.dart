import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../chapter_name.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../reading_spot.dart';
import '../../shelves.dart';
import '../home_opening.dart';
import 'opening.dart';
import 'ways.dart';

class CouchHero extends StatelessWidget {
  const CouchHero(
    this.session,
    this.book, {
    required this.details,
    this.read,
    this.listen,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction details;
  final BookAction? read, listen;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: session.readingSpot,
    builder: (context, spot, _) {
      final saved = spot?.book.id == book.id ? spot : null;
      return CouchOpening(
        session,
        book,
        over: book.percent > 0 || saved != null ? book.author : null,
        title: book.title,
        facts: factsOf(context, book, saved),
        ways: CouchWays(
          session,
          book,
          read: read,
          listen: listen,
          more: (_) => details(book),
        ),
      );
    },
  );
}

String factsOf(BuildContext context, CatalogBook book, ReadingSpot? saved) {
  final words = context.words;
  final standing = HomeOpening.standing(
    context,
    book,
    saved,
    named: (chapter, title) => namedChapter(words, chapter, title),
  );
  final percent = saved?.percent ?? book.percent;
  final share = words.libraryPercentRead(percent);
  return [
    ...standing,
    if (percent > 0 && !book.estimate && !standing.contains(share)) share,
  ].join('  ·  ');
}
