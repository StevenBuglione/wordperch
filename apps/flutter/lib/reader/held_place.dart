import 'package:flutter/widgets.dart';

import '../data/bookmarks.dart';
import '../data/catalog.dart';
import '../ui/haptics.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'reading_session.dart';
import 'ready_chapter.dart';

typedef _Place = ({String href, int offset, String text});

Future<_Place> _saved(LibrarySession session, CatalogBook book) async {
  final r = await ReadingSession.open(
    session.api,
    session.reader.id,
    book.id,
    null,
    book: book,
    downloads: session.downloads,
    offline: session.offline,
  );
  try {
    return (href: r.href, offset: r.offset, text: r.text);
  } finally {
    r.dispose();
  }
}

Future<void> bookmarkPlace(
  BuildContext context,
  LibrarySession session,
  CatalogBook book, {
  ReadingSession? listening,
  ReadyChapter? ready,
}) async {
  try {
    final place = switch ((listening, ready)) {
      (final r?, _) => (href: r.href, offset: r.offset, text: r.text),
      (_, final page?) => (
        href: page.href,
        offset: page.offset,
        text: page.source,
      ),
      _ => await _saved(session, book),
    };
    final marks = Bookmarks(session.api, book.id);
    final kept = await marks.list();
    if (!kept.any((m) => m.href == place.href && m.offset == place.offset)) {
      await marks.add(place.href, place.offset, place.text);
    }
    Haptics.success();
    if (context.mounted) toast(context, context.words.readerBookmarkAdded);
  } on Object catch (e) {
    if (context.mounted) toast(context, humanError(e));
  }
}
