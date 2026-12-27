import '../../data/browse.dart';
import '../../data/catalog.dart';
import '../../data/discovery.dart';

class SeriesVolume {
  const SeriesVolume(this.number, this.book);
  final num? number;
  final CatalogBook? book;

  bool get finished => book?.status == 'finished';
  bool get reading => book?.status == 'reading';
  String? get spoken => number?.toString().replaceFirst(RegExp(r'\.0$'), '');
}

class SeriesOrder {
  SeriesOrder(this.volumes, {this.nextId});

  factory SeriesOrder.of(CollectionDetail group) => SeriesOrder.among(
    group.books,
    missing: group.missing,
    nextId: group.nextId,
  );

  factory SeriesOrder.among(
    List<CatalogBook> books, {
    List<int> missing = const [],
    String? nextId,
  }) {
    final all = [
      for (final book in books) SeriesVolume(book.number, book),
      for (final number in missing) SeriesVolume(number, null),
    ];
    final placed =
        [
          for (final (i, volume) in all.indexed)
            if (volume.number != null) (i, volume),
        ]..sort((a, b) {
          final number = a.$2.number!.compareTo(b.$2.number!);
          return number == 0 ? a.$1.compareTo(b.$1) : number;
        });
    return SeriesOrder([
      for (final (_, volume) in placed) volume,
      ...all.where((volume) => volume.number == null),
    ], nextId: nextId);
  }

  final List<SeriesVolume> volumes;
  final String? nextId;

  late final ordered = [...volumes.where((v) => v.number != null)];
  late final beside = [...volumes.where((v) => v.number == null)];
  late final books = [for (final volume in volumes) ?volume.book];
  bool get numbered => ordered.isNotEmpty;
  int get read => volumes.where((v) => v.finished).length;
  bool get begun => volumes.any((v) => v.finished || v.reading);

  late final SeriesVolume? next =
      volumes.where((v) => v.reading).firstOrNull ??
      volumes
          .where((v) => v.book?.id == nextId && nextId != null && !v.finished)
          .firstOrNull ??
      volumes.where((v) => v.book != null && !v.finished).firstOrNull;

  String? get skipped {
    final target = next;
    if (target == null || target.reading || target.number == null) return null;
    final before = ordered.takeWhile((v) => v != target).toList();
    return before.isNotEmpty && before.last.book == null
        ? before.last.spoken
        : null;
  }

  bool reached(String bookId) {
    final at = volumes.indexWhere((v) => v.book?.id == bookId);
    if (at < 0) return false;
    final target = next;
    return target == null || at <= volumes.indexOf(target);
  }

  static String? before(Details details) {
    final book = details.book;
    if (const {'reading', 'finished'}.contains(book.status)) return null;
    if (book.percent > 0) return null;
    final order = SeriesOrder.among(booksIn(details.series, 'books'));
    final placed = order.ordered.any((v) => v.book?.id == book.id);
    return placed && !order.reached(book.id) ? order.next?.book?.title : null;
  }

  List<CatalogBook> get front {
    final at = next == null ? 0 : books.indexOf(next!.book!);
    return [...books.skip(at), ...books.take(at).toList().reversed];
  }
}
