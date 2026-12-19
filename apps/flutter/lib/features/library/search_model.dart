import 'package:flutter/foundation.dart' show ChangeNotifier;
import 'package:collection/collection.dart';

import 'catalog_index.dart';
import 'recall.dart';

enum Ordering { relevance, title, author }

class SearchModel extends ChangeNotifier {
  SearchModel(
    this.recall, {
    this.shared = false,
    this.seriesOnly = false,
    this.notes,
  }) {
    _refresh();
  }
  final Recall recall;
  final bool shared, seriesOnly;
  final List<PrivateEntry> Function()? notes;
  String _query = '';
  Kind? _scope;
  Ordering _order = Ordering.relevance;
  bool _includeNotes = false;
  List<Hit> _matches = [];
  final _recent = <String>[];

  String get query => _query;
  Kind? get scope => _scope;
  Ordering get order => _order;
  bool get includeNotes => _includeNotes;
  bool get canSearchNotes => !shared && !seriesOnly && notes != null;
  List<String> get recent => List.unmodifiable(_recent);
  Set<Kind> get kinds => _matches.map((e) => e.kind).toSet();
  String? get suggestion => _matches.isEmpty
      ? recall.index.suggest(query, seriesOnly: seriesOnly)
      : null;
  Iterable<String> get completions => query.trim().isEmpty
      ? []
      : _matches
            .where((h) => h.kind != Kind.note && h.kind != Kind.passage)
            .map((h) => h.title)
            .where(
              (s) =>
                  s.toLowerCase().contains(query.trim().toLowerCase()) &&
                  s.toLowerCase() != query.toLowerCase(),
            )
            .toSet()
            .take(3);

  List<Hit> get hits {
    final items = _matches
        .where((e) => scope == null || e.kind == scope)
        .toList();
    if (order != Ordering.relevance) {
      String key(Hit h) => order == Ordering.title
          ? h.title
          : h.recorded
          ? recall.index.albums[h.id].byline
          : recall
                .index
                .books[h.kind == Kind.note ||
                        h.kind == Kind.person ||
                        h.kind == Kind.passage
                    ? 0
                    : h.id]
                .author;
      mergeSort(items, compare: (a, b) => key(a).compareTo(key(b)));
    }
    return items;
  }

  void _refresh() {
    _matches = recall.lookup(
      _query,
      seriesOnly: seriesOnly,
      notes: includeNotes && canSearchNotes ? notes!() : const [],
    );
    if (!kinds.contains(scope)) _scope = null;
  }

  void refresh() {
    _refresh();
    notifyListeners();
  }

  void type(String text) {
    _query = text;
    _scope = null;
    refresh();
  }

  void filter(Kind? kind) {
    _scope = kind;
    notifyListeners();
  }

  void sort(Ordering value) {
    _order = value;
    notifyListeners();
  }

  void toggleNotes() {
    if (!canSearchNotes) return;
    _includeNotes = !includeNotes;
    refresh();
  }

  void submit() {
    final value = query.trim();
    if (shared ||
        seriesOnly ||
        includeNotes ||
        value.length < 2 ||
        value.length > 96) {
      return;
    }
    _recent.removeWhere((v) => v.toLowerCase() == value.toLowerCase());
    _recent.insert(0, value);
    if (_recent.length > 4) _recent.removeLast();
    notifyListeners();
  }

  void resetPrivate() {
    _recent.clear();
    _includeNotes = false;
    type('');
  }
}
