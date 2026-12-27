import 'package:material_ui/material_ui.dart';

import '../../../data/api/calls.g.dart';
import '../../../data/browse.dart';
import '../../../data/films.dart';
import '../../../ui/couch/side_list.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../search/library_find.dart';
import '../library_shelf.dart';
import 'book_feed.dart';

enum LibraryPart {
  added,
  all,
  listening,
  series,
  authors,
  collections,
  finished,
}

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

final class FilmView extends LibraryView {
  const FilmView(this.kind);
  final VideoKind kind;

  static List<FilmView> all(Films films) => [
    if (films.films) const FilmView(VideoKind.film),
    if (films.series) const FilmView(VideoKind.series),
  ];

  @override
  bool operator ==(Object other) => other is FilmView && other.kind == kind;
  @override
  int get hashCode => kind.hashCode;
}

class LibraryContents {
  const LibraryContents(this.shelf, this.genres);
  final LibraryShelf shelf;
  final List<String> genres;

  static String _key(LibraryPart part) => part.name;
  Object? missed(LibraryView view) => switch (view) {
    PartView(:final part) => shelf.missed[_key(part)],
    GenreView() || FilmView() => null,
  };

  static const search = 'search';
  static const _everyGroup = 1 << 20;
  static const _fewest = 3, _most = 16;

  static Future<LibraryContents> load(
    LibrarySession session, [
    LibraryContents? before,
  ]) async {
    final (shelf, genres) = await (
      LibraryShelf.load(session, 'added', rows: _everyGroup),
      _genres(session),
    ).wait;
    return LibraryContents(
      shelf.keeping(before?.shelf),
      genres ?? before?.genres ?? const [],
    );
  }

  static Future<List<String>?> _genres(LibrarySession session) async {
    try {
      final found = await ApiCalls(session.api).readerGenres();
      return [
        for (final one in found.genres.take(_most))
          if (one.books >= _fewest) one.name_,
      ];
    } on Object catch (_) {
      return null;
    }
  }

  bool has(LibraryView view) => switch (view) {
    GenreView(:final name) => genres.contains(name),
    FilmView() => true,
    PartView(:final part) => switch (part) {
      LibraryPart.added || LibraryPart.all => true,
      _ when shelf.missed.containsKey(_key(part)) => true,
      LibraryPart.finished ||
      LibraryPart.listening => shelf.tiles.containsKey(part.name),
      LibraryPart.series => shelf.series.isNotEmpty,
      LibraryPart.authors => shelf.authors.isNotEmpty,
      LibraryPart.collections => shelf.collections.isNotEmpty,
    },
  };

  List<CollectionRef> groups(GroupType type) =>
      type == GroupType.series ? shelf.series : shelf.authors;

  List<SideItem> items(BuildContext context, Films films) {
    final words = context.words;
    return [
      (
        id: LibraryContents.search,
        name: words.appTabSearch,
        small: false,
        heading: null,
      ),
      for (final part in LibraryPart.values)
        if (has(PartView(part)))
          (
            id: PartView(part),
            name: _name(words, part),
            small: false,
            heading: null,
          ),
      for (final (i, view) in FilmView.all(films).indexed)
        (
          id: view,
          name: view.kind == VideoKind.film
              ? words.watchFilms
              : words.watchTvSeries,
          small: false,
          heading: i == 0 ? words.watchToWatch : null,
        ),
      for (final (i, name) in genres.indexed)
        (
          id: GenreView(name),
          name: name,
          small: true,
          heading: i == 0 ? words.libraryBookFactGenres : null,
        ),
    ];
  }

  static FindIn? finds(LibraryView view) => switch (view) {
    FilmView() => const FindIn.films(),
    GenreView(:final name) => FindIn.shelf('all', genre: name),
    PartView(:final part) => switch (part) {
      LibraryPart.added => null,
      LibraryPart.all => const FindIn.shelf('all'),
      _ => FindIn.shelf(part.name),
    },
  };

  static BookFeed feed(LibrarySession session, LibraryView view) =>
      switch (view) {
        GenreView(:final name) => BookFeed(session, genre: name),
        PartView(part: LibraryPart.all) => BookFeed(session, sort: 'title'),
        PartView(
          part: final part && (LibraryPart.finished || LibraryPart.listening),
        ) =>
          BookFeed(session, status: part.name),
        _ => BookFeed(session),
      };

  static String _name(ReaderStrings words, LibraryPart part) => switch (part) {
    LibraryPart.added => words.libraryRecentlyAddedHeading,
    LibraryPart.all => words.tvAllBooks,
    LibraryPart.series => words.librarySeries,
    LibraryPart.authors => words.libraryAuthors,
    LibraryPart.collections => words.libraryCollections,
    LibraryPart.finished => words.libraryFilterFinished,
    LibraryPart.listening => words.libraryFilterListening,
  };
}
