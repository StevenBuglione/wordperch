import 'writing_session.dart';
import 'package:collection/collection.dart';
import '../../domain/book.dart';
import 'note.dart';

enum Shelf {
  all('All notes'),
  inbox('Inbox'),
  recent('Recent'),
  favorite('Favorites'),
  source('With a passage'),
  group('Collection');

  const Shelf(this.label);
  final String label;
}

enum Facet { book, topic, folder, device, series }

typedef Filter = ({
  Shelf shelf,
  String collection,
  String query,
  Map<Facet, String> facets,
});
const everything = (
  shelf: Shelf.all,
  collection: '',
  query: '',
  facets: <Facet, String>{},
);

/// Views contain references to notes, so edits follow them across collections.
class Journal {
  Journal(this.books, this.notes);
  final List<Book> books;
  final List<Note> notes;
  final _writers = <Note, WritingSession>{};
  WritingSession writer(Note n) =>
      _writers.putIfAbsent(n, () => WritingSession(n));
  final trail = <Note>[];
  void follow(Note old, Note next) {
    if (old != next) {
      final index = trail.indexOf(next);
      if (index < 0) {
        trail.add(old);
      } else {
        trail.removeRange(index, trail.length);
      }
      opened(next);
    }
  }

  final recent = <Note>[],
      selected = <Note>{},
      saved = <String, Filter>{},
      groups = <String, Set<Note>>{};
  Filter filter = everything;
  String get query => filter.query;
  String get label => filter.shelf == Shelf.group
      ? filter.collection
      : filter.facets.values.firstOrNull ?? filter.shelf.label;
  bool get filtering =>
      filter != everything &&
      (filter.facets.isNotEmpty ||
          query.isNotEmpty ||
          filter.shelf != Shelf.all);
  void search(String value) => filter = (
    shelf: filter.shelf,
    collection: filter.collection,
    query: value,
    facets: filter.facets,
  );
  void choose(Shelf value, [String collection = '']) {
    filter = (
      shelf: value,
      collection: collection,
      query: '',
      facets: everything.facets,
    );
  }

  void toggle(Facet key, String value) {
    final updated = {...filter.facets};
    if (updated[key] == value) {
      updated.remove(key);
    } else {
      updated[key] = value;
    }
    filter = (
      shelf: filter.shelf,
      collection: filter.collection,
      query: query,
      facets: Map.unmodifiable(updated),
    );
  }

  void opened(Note n) {
    recent.remove(n);
    recent.insert(0, n);
  }

  void collect(String name, Iterable<Note> pages) {
    if (name.trim().isEmpty || pages.isEmpty) return;
    groups.putIfAbsent(name.trim(), () => {}).addAll(pages);
    selected.clear();
  }

  void save(String name) {
    if (name.trim().isNotEmpty) saved[name.trim()] = filter;
  }

  Iterable<String> values(Note n, Facet key) => switch (key) {
    Facet.book => [if (!n.inbox) books[n.book].title],
    Facet.topic => n.tags,
    Facet.folder => [if (n.folder.isNotEmpty) n.folder],
    Facet.device => [n.device],
    Facet.series => [
      if (!n.inbox && books[n.book].series != null) books[n.book].series!,
    ],
  };
  Set<String> options(Facet key) => notes.expand((n) => values(n, key)).toSet();
  Set<Note> _tagged = {};
  String lastTag = '';
  bool get canUndo => _tagged.isNotEmpty;
  void tag(String name) {
    if (name.trim().isEmpty) return;
    lastTag = name.trim();
    _tagged = selected.where((n) => n.tags.add(lastTag)).toSet();
    selected.clear();
  }

  void undoTag() {
    for (final n in _tagged) {
      n.tags.remove(lastTag);
    }
    _tagged.clear();
  }

  List<Note> get results {
    final text = query.toLowerCase().trim();
    final items =
        (switch (filter.shelf) {
              Shelf.all => notes,
              Shelf.group => groups[filter.collection] ?? <Note>{},
              Shelf.favorite => notes.where((n) => n.favorite),
              Shelf.inbox => notes.where((n) => n.inbox),
              Shelf.source => notes.where((n) => n.source.isNotEmpty),
              Shelf.recent => recent,
            })
            .where((n) => n.body.text.isNotEmpty || n.title.text.isNotEmpty)
            .where(
              (n) => filter.facets.entries.every(
                (e) => values(n, e.key).contains(e.value),
              ),
            )
            .where(
              (n) =>
                  text.isEmpty ||
                  [
                    n.title.text,
                    n.body.text,
                    n.source,
                    ...n.tags,
                    books[n.book].title,
                    books[n.book].author,
                  ].any((s) => s.toLowerCase().contains(text)),
            )
            .toList();
    if (filter.shelf == Shelf.recent) return items;
    return filter.facets.containsKey(Facet.book)
        ? items.sortedBy<num>((n) => n.chapter)
        : items.sortedBy<num>((n) => n.favorite ? 0 : 1);
  }
}
