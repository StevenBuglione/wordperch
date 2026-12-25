import 'package:material_ui/material_ui.dart';

import '../../../data/api/calls.g.dart';
import '../../../data/browse.dart';
import '../../../ui/couch/side_list.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../library_shelf.dart';
import 'book_feed.dart';

enum LibraryPart { added, reading, all, series, authors, collections, finished }

sealed class LibraryView {
  const LibraryView();
}

final class PartView extends LibraryView {
  const PartView(this.part);
  final LibraryPart part;

  @override
  bool operator ==(Object other) => other is PartView && other.part == part;
  @override
  int get hashCode => part.hashCode;
}

final class GenreView extends LibraryView {
  const GenreView(this.name);
  final String name;

  @override
  bool operator ==(Object other) => other is GenreView && other.name == name;
  @override
  int get hashCode => name.hashCode;
}

class LibraryContents {
  const LibraryContents(this.shelf, this.genres);
  final LibraryShelf shelf;
  final List<String> genres;

  static const _everyGroup = 1 << 20;
  static const _fewest = 3, _most = 16;

  static Future<LibraryContents> load(LibrarySession session) async {
    final (shelf, genres) = await (
      LibraryShelf.load(session, 'added', rows: _everyGroup),
      _genres(session),
    ).wait;
    return LibraryContents(shelf, genres);
  }

  static Future<List<String>> _genres(LibrarySession session) async {
    try {
      final found = await ApiCalls(session.api).readerGenres();
      return [
        for (final one in found.genres.take(_most))
          if (one.books >= _fewest) one.name_,
      ];
    } on Object catch (_) {
      return const [];
    }
  }

  bool has(LibraryView view) => switch (view) {
    GenreView(:final name) => genres.contains(name),
    PartView(:final part) => switch (part) {
      LibraryPart.added || LibraryPart.all => true,
      LibraryPart.reading => shelf.tiles.containsKey('reading'),
      LibraryPart.finished => shelf.tiles.containsKey('finished'),
      LibraryPart.series => shelf.series.isNotEmpty,
      LibraryPart.authors => shelf.authors.isNotEmpty,
      LibraryPart.collections => shelf.collections.isNotEmpty,
    },
  };

  List<CollectionRef> groups(GroupType type) =>
      type == GroupType.series ? shelf.series : shelf.authors;

  List<SideItem> items(BuildContext context) {
    final words = context.words;
    return [
      for (final part in LibraryPart.values)
        if (has(PartView(part)))
          (
            id: PartView(part),
            name: _name(words, part),
            icon: _icon(part),
            heading: null,
          ),
      for (final (i, name) in genres.indexed)
        (
          id: GenreView(name),
          name: name,
          icon: Icons.tag,
          heading: i == 0 ? words.libraryBookFactGenres : null,
        ),
    ];
  }

  static BookFeed feed(LibrarySession session, LibraryView view) =>
      switch (view) {
        GenreView(:final name) => BookFeed(session, genre: name),
        PartView(part: LibraryPart.all) => BookFeed(session, sort: 'title'),
        PartView(part: LibraryPart.reading) => BookFeed(
          session,
          status: 'reading',
        ),
        PartView(part: LibraryPart.finished) => BookFeed(
          session,
          status: 'finished',
        ),
        _ => BookFeed(session),
      };

  static String _name(ReaderStrings words, LibraryPart part) => switch (part) {
    LibraryPart.added => words.libraryRecentlyAdded,
    LibraryPart.reading => words.libraryFilterReading,
    LibraryPart.all => words.notesAllBooks,
    LibraryPart.series => words.librarySeries,
    LibraryPart.authors => words.libraryAuthors,
    LibraryPart.collections => words.libraryCollections,
    LibraryPart.finished => words.libraryFilterFinished,
  };

  static IconData _icon(LibraryPart part) => switch (part) {
    LibraryPart.added => Icons.schedule,
    LibraryPart.reading => Icons.menu_book,
    LibraryPart.all => Icons.grid_view,
    LibraryPart.series => Icons.collections_bookmark_outlined,
    LibraryPart.authors => Icons.people_outline,
    LibraryPart.collections => Icons.bookmarks_outlined,
    LibraryPart.finished => Icons.check_circle_outline,
  };
}
