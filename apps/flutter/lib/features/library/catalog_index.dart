import 'package:collection/collection.dart';
import '../../catalog/samples.dart';
import '../../domain/book.dart';

enum Kind {
  book('Books', 'Book'),
  series('Series', 'Series'),
  author('Authors', 'Author'),
  audio('Audio', 'Audiobook'),
  podcast('Podcasts', 'Podcast'),
  person('Characters', 'Character'),
  passage('Passages', 'Passage'),
  note('Notes', 'Note');

  const Kind(this.scope, this.label);
  final String scope, label;
}

class Hit {
  const Hit(this.kind, this.id, this.title, this.subtitle);
  final Kind kind;
  final int id;
  final String title, subtitle;
  Hit withSubtitle(String value) => Hit(kind, id, title, value);
  bool get recorded => kind == Kind.audio || kind == Kind.podcast;
  bool get named => kind == Kind.series || kind == Kind.author;
}

List<String> tokens(String s) => s
    .toLowerCase()
    .split(RegExp(r'[\s’.,&?!"“”:\-]+'))
    .where((s) => s.isNotEmpty)
    .toList();

/// Static, public search fields. Private text belongs to a separate, opt-in source.
class CatalogIndex {
  CatalogIndex(this.books, this.albums, this.order);
  final List<Book> books;
  final List<Recording> albums;
  final List<int> order;
  late final authors = groupBy<int, String>(
    List.generate(books.length, (i) => i),
    (i) => books[i].author,
  );
  late final cycles = groupBy<int, String>(
    List.generate(books.length, (i) => i).where((i) => books[i].series != null),
    (i) => books[i].series!,
  )..values.forEach((ids) => ids.sortBy<num>((i) => books[i].volume!));

  Hit album(int id) {
    final a = albums[id];
    final kind = id < 3 ? Kind.audio : Kind.podcast;
    return Hit(
      kind,
      id,
      a.title,
      '${kind.label} · ${a.byline.split("   ").first}',
    );
  }

  Hit book(int id) {
    final b = books[id];
    return Hit(
      Kind.book,
      id,
      b.title,
      b.series == null ? b.author : '${b.series} · Book ${b.volume}',
    );
  }

  late final entries = <Hit>[
    ...order.map(book),
    for (final e in cycles.entries)
      Hit(
        Kind.series,
        e.value.first,
        e.key,
        'Series · ${e.value.length} books',
      ),
    for (final e in authors.entries)
      Hit(
        Kind.author,
        e.value.first,
        e.key,
        'Author · ${e.value.length} ${e.value.length == 1 ? "book" : "books"}',
      ),
    for (int i = 0; i < albums.length; i++) album(i),
  ];

  String related(Hit h) {
    if (h.recorded) return albums[h.id].byline;
    if (h.kind == Kind.author) return '';
    final b = books[h.id];
    return [
      b.author,
      ?b.series,
      b.genre,
      if (b.volume != null) 'book ${b.volume}',
    ].join(' ');
  }

  int? _rank(Hit h, List<String> parts) {
    final title = tokens(h.title);
    final key = title.skipWhile((w) => w == 'the').join(' ');
    final query = parts.join(' ');
    if (title.join(' ') == query || key == query) return 0;
    if (key.startsWith(query)) return 1;
    if (parts.every((p) => title.any((w) => w.startsWith(p)))) return 2;
    if (parts.every((p) => title.any((w) => w.contains(p)))) return 3;
    final fields = [...title, ...tokens(related(h))];
    if (parts.every((p) => fields.any((w) => w.startsWith(p)))) return 4;
    return null;
  }

  List<Hit> search(String query, {bool seriesOnly = false}) {
    final parts = tokens(query);
    final pool = entries.where((e) => !seriesOnly || e.kind == Kind.series);
    if (parts.isEmpty) {
      return pool.where((e) => seriesOnly || e.kind == Kind.book).toList();
    }
    final ranked = <({Hit hit, int rank})>[];
    for (final h in pool) {
      final score = _rank(h, parts);
      if (score != null) {
        ranked.add((hit: h, rank: score * 2 + (h.named ? 0 : 1)));
      }
    }
    mergeSort(ranked, compare: (a, b) => a.rank.compareTo(b.rank));
    return ranked.map((r) => r.hit).toList();
  }

  String? suggest(String query, {bool seriesOnly = false}) {
    final parts = tokens(query);
    if (parts.isEmpty || parts.length > 6) return null;
    final vocabulary = entries
        .where((e) => !seriesOnly || e.kind == Kind.series)
        .expand((h) => tokens(h.title))
        .toSet();
    final word = parts.whereNot(vocabulary.contains).singleOrNull;
    if (word == null || word.length < 4 || word.length > 32) return null;
    final replacement = vocabulary.where((v) => _near(word, v)).singleOrNull;
    if (replacement == null) return null;
    final proposed = parts.map((w) => w == word ? replacement : w).join(' ');
    return search(proposed, seriesOnly: seriesOnly).isEmpty ? null : proposed;
  }

  bool _near(String a, String b) {
    if ((a.length - b.length).abs() > 1) return false;
    var i = 0;
    while (i < a.length && i < b.length && a[i] == b[i]) {
      i++;
    }
    if (a.length > b.length) return a.replaceRange(i, i + 1, '') == b;
    if (b.length > a.length) return b.replaceRange(i, i + 1, '') == a;
    return i < a.length &&
        (a.substring(i + 1) == b.substring(i + 1) ||
            i + 1 < a.length &&
                a[i] == b[i + 1] &&
                a[i + 1] == b[i] &&
                a.substring(i + 2) == b.substring(i + 2));
  }
}
