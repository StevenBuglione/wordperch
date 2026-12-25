import '../../data/activity.dart';
import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../data/discovery.dart';
import '../library_session.dart';

class HomeFeed {
  HomeFeed(this.session, this.home, int wpm)
    : activity = session.offline
          ? null
          : Activity(
              session.api,
            ).read().then<ReadingActivity?>((v) => v, onError: (_) => null),
      personal = session.offline
          ? null
          : session
                .personal(wpm)
                .then((rows) => rows, onError: (_) => <String, BookRow>{});

  final LibrarySession session;
  final Discovery home;
  final Future<ReadingActivity?>? activity;
  final Future<Map<String, BookRow>>? personal;
  final _series = <String, Future<Json?>>{};

  static const few = 8;
  static const guesses = {'short', 'authors', 'because', 'recent', 'shelf'};

  bool get small => !home.offline && home.titles.length < few;
  bool leavesOut(String row) => small && guesses.contains(row);

  Future<Json?> facts(String book) => _series[book] ??= session.offline
      ? Future.value()
      : session.catalog
            .details(book)
            .then((Json v) => v['series'] as Json?, onError: (_) => null);

  List<CatalogBook> get alsoOnShelf {
    final shown = {
      home.featured?.id,
      for (final id in const ['also', 'series', 'upnext', 'borrowed'])
        for (final row in home.groups[id] ?? const <BookRow>[])
          for (final book in row.books) book.id,
    };
    return [
      for (final book in home.titles)
        if (!shown.contains(book.id)) book,
    ];
  }
}
