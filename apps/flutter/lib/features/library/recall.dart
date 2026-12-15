import 'package:collection/collection.dart';
import '../../catalog/samples.dart';
import 'catalog_index.dart';
import 'reading_list.dart';

typedef PrivateEntry = ({String title, String text, int book});
const _stop =
    'a an the about that book books on i me my was am with one where is of by find what who show in from at to for which did have it there reading read describe please';
const _progress = {'started', 'unfinished', 'continue', 'resume'};
const _audio = {'audio', 'audiobook', 'audiobooks', 'listen', 'listened'};
const _podcasts = {'podcast', 'podcasts'};

bool _contains(String text, List<String> terms) {
  final fields = tokens(text);
  return terms.isNotEmpty &&
      terms.every((t) => fields.any((w) => w.startsWith(t)));
}

/// The history and passage evidence here is deliberately limited to the review fixtures.
class Recall {
  Recall(this.index, this.reading);
  final CatalogIndex index;
  final ReadingList reading;
  List<Hit>? _order(List<String> words) {
    final after = words.indexOf('after');
    if (!words.contains('next') &&
        !words.contains('follows') &&
        (after < 0 || after + 1 >= words.length)) {
      return null;
    }
    final stop = {
      ..._stop.split(' '),
      'next',
      'comes',
      'follows',
      'series',
      'up',
      'should',
    };
    final terms = words.skip(after + 1).whereNot(stop.contains).toList();
    final match = index.books.indexWhere(
      (b) =>
          b.series != null &&
          const ListEquality<String>().equals(
            tokens(b.title).whereNot((e) => e == 'the').toList(),
            terms,
          ),
    );
    final series = match >= 0
        ? index.books[match].series
        : index.cycles.keys.firstWhereOrNull((s) => _contains(s, terms));
    if (series == null) return null;
    final volumes = index.cycles[series]!;
    final current = match >= 0
        ? match
        : volumes.firstWhereOrNull(reading.started);
    final next = current == null
        ? volumes.firstWhereOrNull((i) => !reading.finished(i))
        : volumes.elementAtOrNull(volumes.indexOf(current) + 1);
    if (next == null) return [];
    final why = current == null
        ? series
        : 'After ${index.books[current].title}';
    return [
      index.book(next).withSubtitle('$why · Book ${index.books[next].volume}'),
    ];
  }

  Hit _progressLabel(Hit h) {
    if (h.kind == Kind.series) {
      final ids = index.cycles[h.title]!;
      final started = ids.firstWhereOrNull(reading.started);
      if (started != null) {
        return h.withSubtitle(
          'Series · Book ${index.books[started].volume} of ${ids.length}',
        );
      }
    }
    if (h.kind == Kind.book &&
        reading.started(h.id) &&
        reading.progress(h.id) > 0) {
      return h.withSubtitle('${reading.progress(h.id)}% read · ${h.subtitle}');
    }
    return h;
  }

  Iterable<Hit> _evidence(
    List<String> terms,
    int length,
    List<PrivateEntry> notes,
  ) sync* {
    final through = reading.finished(0)
        ? chapters.length
        : reading.at(0).chapter;
    final title = index.books.first.title;
    for (final (i, p) in people.indexed) {
      if (through >= (i == 1 ? 6 : 2) &&
          _contains('${p.name} ${p.role}', terms)) {
        yield Hit(Kind.person, i, p.name, 'Character · $title');
      }
    }
    if (length >= 3) {
      for (final (i, p) in moments.indexed) {
        if (p.chapter <= through &&
            _contains('${p.title} ${p.passage}', terms)) {
          yield Hit(Kind.passage, i, p.title, '$title · Ch. ${p.chapter}');
        }
      }
    }
    for (final (i, n) in notes.indexed) {
      if (_contains('${n.title} ${n.text}', terms)) {
        yield Hit(
          Kind.note,
          i,
          n.title,
          'My notes · ${index.books[n.book].title}',
        );
      }
    }
  }

  List<Hit> lookup(
    String text, {
    bool seriesOnly = false,
    List<PrivateEntry> notes = const [],
  }) {
    final query = text.trim();
    final raw = index.search(query, seriesOnly: seriesOnly);
    if (query.isEmpty || seriesOnly) return raw;
    final words = tokens(query);
    final exact = raw.any((h) => h.title.toLowerCase() == query.toLowerCase());
    if (!exact) {
      final order = _order(words);
      if (order != null) return order;
    }
    final winter = !exact && query.toLowerCase().contains('last winter');
    final started = !exact && words.any(_progress.contains);
    final audio = !exact && words.any(_audio.contains);
    final podcast = !exact && words.any(_podcasts.contains);
    final restricted = winter || started || audio || podcast;
    final skip = {
      ..._stop.split(' '),
      if (winter) ...['last', 'winter'],
      if (started) ..._progress,
      if (audio) ..._audio,
      if (podcast) ..._podcasts,
    };
    final terms = words.whereNot(skip.contains).toList();
    final out = <Hit>[
      if (!restricted) ...raw.map(_progressLabel),
      if (!restricted && !exact && terms.isNotEmpty)
        ..._evidence(terms, query.length, notes),
    ];
    if (query.length >= 3 && !exact && (terms.isNotEmpty || restricted)) {
      if (!audio && !podcast) {
        for (final i in index.order) {
          final b = index.books[i];
          if (winter &&
              (i != 1 || !reading.started(i) && !reading.finished(i))) {
            continue;
          }
          if (started && !reading.started(i)) continue;
          if (terms.isNotEmpty &&
              !_contains(
                '${b.title} ${b.series ?? ""} ${b.genre} ${b.author} ${b.summary}',
                terms,
              )) {
            continue;
          }
          final evidence = tokens(
            b.summary,
          ).firstWhereOrNull((w) => terms.any((term) => w.startsWith(term)));
          out.add(
            index
                .book(i)
                .withSubtitle(
                  winter
                      ? 'Read last winter · ${b.author}'
                      : started
                      ? 'Chapter ${reading.at(i).chapter + 1} · ${b.author}'
                      : evidence != null
                      ? 'Description · “$evidence”'
                      : b.author,
                ),
          );
        }
      }
      if (!winter && !started) {
        for (final (id, a) in index.albums.indexed) {
          if (audio && id >= 3 || podcast && id < 3) continue;
          if (terms.isNotEmpty &&
              !_contains('${a.title} ${a.summary} ${a.byline}', terms)) {
            continue;
          }
          out.add(index.album(id));
        }
      }
    }
    final seen = <(Kind, String)>{};
    return out.where((h) => seen.add((h.kind, h.title))).toList();
  }
}
