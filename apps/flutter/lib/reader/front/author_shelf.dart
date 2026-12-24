import '../../data/browse.dart';
import '../../data/catalog.dart';
import 'series_order.dart';

enum NextWhy { reading, continues, begins, shortest, only }

typedef AuthorNext = ({NextWhy why, CatalogBook book, String? series});

class AuthorSeries {
  const AuthorSeries(this.id, this.name, this.order);
  final String id, name;
  final SeriesOrder order;
}

class AuthorShelf {
  AuthorShelf(this.group, {this.readingOrder = const []})
    : series = _series(group.books);

  final CollectionDetail group;
  final List<String> readingOrder;
  final List<AuthorSeries> series;

  static List<AuthorSeries> _series(List<CatalogBook> books) {
    final sets = <String, List<CatalogBook>>{};
    for (final book in books) {
      if (_seriesOf(book) case final id?) (sets[id] ??= []).add(book);
    }
    final all = [
      for (final MapEntry(:key, :value) in sets.entries)
        AuthorSeries(key, value.first.series!, SeriesOrder.among(value)),
    ];
    return [
      ...all.where((one) => one.order.begun),
      ...all.where((one) => !one.order.begun),
    ];
  }

  static String? _seriesOf(CatalogBook book) =>
      book.series?.trim().isNotEmpty == true ? book.seriesId : null;

  List<CatalogBook> get books => group.books;
  int get read => books.where((b) => b.status == 'finished').length;
  CatalogBook? get only => books.length == 1 ? books.single : null;
  List<CatalogBook> get alone => [
    for (final book in books)
      if (_seriesOf(book) == null) book,
  ];

  AuthorNext? next(int? Function(CatalogBook book) minutes) {
    if (only case final book?) {
      return (why: NextWhy.only, book: book, series: null);
    }
    final open = {
      for (final book in books)
        if (book.status == 'reading') book.id: book,
    };
    final reading =
        readingOrder.map((id) => open[id]).nonNulls.firstOrNull ??
        open.values.firstOrNull;
    if (reading != null) {
      return (why: NextWhy.reading, book: reading, series: null);
    }
    for (final one in series) {
      if (one.order.next case SeriesVolume(
        :final book?,
      ) when one.order.numbered) {
        return (
          why: one.order.begun ? NextWhy.continues : NextWhy.begins,
          book: book,
          series: one.name,
        );
      }
    }
    final timed = [
      for (final book in books)
        if (book.status == 'unread') (minutes(book), book),
    ];
    if (timed.isEmpty || timed.any((one) => one.$1 == null)) return null;
    timed.sort((a, b) => a.$1!.compareTo(b.$1!));
    return (why: NextWhy.shortest, book: timed.first.$2, series: null);
  }
}
