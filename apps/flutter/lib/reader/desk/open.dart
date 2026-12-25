import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/edition.dart';
import '../../data/progress.dart';
import '../../data/reading_settings.dart';
import '../../domain/last_lines.dart';
import '../front/reading_button.dart';
import '../library_session.dart';
import '../shelves.dart';
import 'stopped_page.dart';

bool hasWhereStopped(LibrarySession session, CatalogBook book) =>
    !session.offline &&
    book.loan == null &&
    book.percent > 0 &&
    book.percent < 100 &&
    book.status != 'finished';

Future<List<String>> stoppedLines(
  LibrarySession session,
  CatalogBook book,
) async {
  final editions = Editions(session.api);
  final edition = await editions.prepare(book.id);
  if (edition.layout == 'comic' || edition.layout == 'pdf-scan') {
    return const [];
  }
  final place = await Progress(
    session.api,
    edition.id,
    session.reader.id,
  ).current();
  final at = edition.chapters.indexOf(place?.href ?? '');
  if (place == null || at < 0) return const [];
  final here = lastLines(
    await editions.chapter(edition, place.href),
    place.offset,
  );
  if (here.length > 2 || at == 0) return here;
  final before = await editions.chapter(edition, edition.chapters[at - 1]);
  return [
    ...lastLines(before, before.length, most: 5 - here.length, room: 420),
    ...here,
  ];
}

Future<void> openWhereStopped(
  BuildContext context,
  LibrarySession session,
  CatalogBook book, {
  required BookAction read,
  BookAction? listen,
}) async {
  final still = MediaQuery.disableAnimationsOf(context);
  final way = await Navigator.of(context).push<ReadingWay>(
    PageRouteBuilder(
      transitionDuration: Duration(milliseconds: still ? 0 : 520),
      reverseTransitionDuration: Duration(milliseconds: still ? 0 : 320),
      pageBuilder: (_, _, _) =>
          StoppedPage(session, book, listens: listen != null),
      transitionsBuilder: (_, shown, _, child) =>
          FadeTransition(opacity: shown, child: child),
    ),
  );
  if (way == null) return;
  if (way == ReadingWay.listen && listen != null) return listen(book);
  await readIn(session, book, way, () => read(book));
}
