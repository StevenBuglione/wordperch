import '../../../data/browse.dart';
import '../../../data/catalog.dart';
import '../../../data/films.dart';
import '../../search/results_model.dart';

abstract final class SearchOrder {
  static List<CatalogBook> books(SearchResults hits) {
    final seen = <String>{};
    return [
      for (final book in [?hits.best, ...hits.books])
        if (seen.add(book.id)) book,
    ];
  }

  static List<Object> top(
    SearchResults hits,
    String term, {
    List<VideoCard> films = const [],
  }) {
    final best = hits.collectionFor(term);
    List<Object> kind(List<CollectionRef> all) => [
      ?all.where((one) => one == best).firstOrNull,
      ...all.where((one) => one != best),
    ];
    final (authors, series) = (kind(hits.authors), kind(hits.series));
    final books = SearchOrder.books(hits);
    final lines = switch (best?.type) {
      GroupType.author => [authors, series, books],
      GroupType.series => [series, authors, books],
      _ => [books, authors, series],
    };
    const rounds = 2;
    return [
      for (var i = 0; i < rounds; i++)
        for (final line in [...lines, films]) ?line.elementAtOrNull(i),
      for (final line in [books, series, authors, films]) ...line.skip(rounds),
    ];
  }
}
