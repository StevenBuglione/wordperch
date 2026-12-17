import '../domain/study_forms.dart';
import '../domain/note_facts.dart';
import '../data/note_pins.dart';
import '../data/offline/storage.dart';
import '../data/offline/platform_store.dart';
import '../data/offline/note_overlay.dart';
import 'dart:async';
import 'package:flutter/foundation.dart';
import '../data/api.dart';
import '../data/notebook.dart';
import '../domain/study_entry.dart';

enum NoteFilter {
  all('All notes'),
  note('Notes'),
  highlight('Highlights'),
  question('Questions'),
  quote('Quotes'),
  pinned('Pinned'),
  study('Study'),
  due('Due for review'),
  unplaced('Needs a passage');

  const NoteFilter(this.label);
  final String label;
}

class NotebookIndex extends ChangeNotifier {
  StreamSubscription<void>? _notesEvents, _gradeEvents;
  NotebookIndex(this.repository) {
    _gradeEvents = repository.reviews?.events.listen((_) => notifyListeners());
    final queue = repository.notes.queue;
    if (queue == null) return;
    var previous = queue.waiting.length;
    _notesEvents = queue.events.listen((_) {
      final count = queue.waiting.length;
      final sent = count < previous;
      previous = count;
      if (sent) {
        // Reconcile revisions and newly added notes once the queue drains.
        reset();
        unawaited(load(all: true));
      } else {
        _project();
      }
    });
  }
  final Notebook repository;
  late final pins = NotePins(
    platformStore(),
    ownerKey(
      repository.api.server,
      repository.notes.reader,
      display: repository.api.isDisplay,
    ),
  );
  StudyForms forms = StudyForms.defaults;
  var catalog = NoteCatalog([]);
  NoteOrder order = NoteOrder.recent;
  bool _closed = false;
  Future<void> restorePins() async {
    try {
      await pins.load();
      if (!_closed) notifyListeners();
    } catch (_) {
      // An unavailable or damaged pin list must not hide the reader's notes.
    }
  }

  Future<void> togglePin(String id) async {
    if (!catalog.byId.containsKey(id)) return;
    await pins.toggle(id);
    if (!_closed) notifyListeners();
  }

  final _remote = <String, Json>{};
  void _project() {
    final visible =
        repository.notes.queue?.overNotebook(_remote.values) ?? _remote.values;
    catalog = NoteCatalog(visible);
    notifyListeners();
  }

  Json? _cursor;
  bool more = true, loading = false;
  Object? error;
  int _generation = 0;
  Timer? _debounce;
  String get search => _query;
  String _query = '';
  NoteFilter filter = NoteFilter.all;
  String? source;
  String? get book => catalog.sources[source]?.first.book;
  bool get filtering =>
      _query.isNotEmpty ||
      filter != NoteFilter.all ||
      source != null ||
      order != NoteOrder.recent;
  List<NoteFacts> get sources =>
      catalog.sources.values.map((items) => items.first).toList()
        ..sort((a, b) => a.book.toLowerCase().compareTo(b.book.toLowerCase()));
  String? get exportBook {
    if (source == null || more || error != null) return null;
    return catalog.sources[source]?.first.note['bookId'] as String?;
  }

  List<Json> get due =>
      visible.where(isDue).toList()
        ..sort((a, b) => _dueAt(a).compareTo(_dueAt(b)));
  int _dueAt(Json n) {
    final at = (n["review"] as Json)["dueAt"] as int? ?? 0;
    return at > 0 ? at : 9007199254740991;
  }

  bool isDue(Json n) =>
      n['kind'] == 'note' &&
      (n['review'] as Json?)?['due'] == true &&
      (repository.reviews?.available(n['review'] as Json) ?? true) &&
      StudyEntry.parse(n['body'] as String).format == EntryFormat.flashcard;
  List<NoteFacts> get base =>
      catalog.filter(_query, source: source, order: order);
  List<Json> get visible {
    return base
        .where((entry) {
          final n = entry.note;
          return switch (filter) {
            NoteFilter.all => true,
            NoteFilter.note => entry.category == NoteCategory.note,
            NoteFilter.question => entry.category == NoteCategory.question,
            NoteFilter.quote => entry.category == NoteCategory.quote,
            NoteFilter.highlight => entry.category == NoteCategory.highlight,
            NoteFilter.pinned => pins.ids.contains(entry.id),
            NoteFilter.study =>
              n['kind'] == null ||
                  n['kind'] == 'study' ||
                  entry.entry.format != EntryFormat.note,
            NoteFilter.due => isDue(n),
            NoteFilter.unplaced => entry.unplaced,
          };
        })
        .map((item) => item.note)
        .toList();
  }

  void query(String input) {
    _query = input.trim().toLowerCase();
    notifyListeners();
    _debounce?.cancel();
    if (filtering) {
      _debounce = Timer(
        const Duration(milliseconds: 180),
        () => load(all: true),
      );
    }
  }

  void narrow(NoteFilter kind, String? sourceKey) {
    filter = kind;
    source = sourceKey;
    notifyListeners();
    if (filtering) unawaited(load(all: true));
  }

  void reset() {
    _generation++;
    _exhaust = false;
    // Hold the last page until its replacement arrives. Keep its passage
    // anchors if the server becomes unreachable during reconciliation.
    _cursor = null;
    loading = false;
    more = true;
    unawaited(load(all: filtering));
  }

  Future<void>? _pending;
  bool _exhaust = false;
  Future<void> load({bool all = false}) {
    if (!more) return Future.value();
    _exhaust |= all;
    if (loading) return _pending ?? Future.value();
    return _pending = _read();
  }

  Future<void> _read() async {
    final generation = _generation;
    loading = true;
    error = null;
    notifyListeners();
    try {
      do {
        final page = await repository.page(_cursor);
        if (generation != _generation) return;
        if (_cursor == null) {
          _remote.clear();
          forms = page.forms;
        }
        for (final n in page.entries) {
          _remote[n['id'] as String] = n;
        }
        _cursor = page.entries.lastOrNull;
        more = page.more;
        if (more) _project();
      } while (more && (_exhaust || filtering) && generation == _generation);
    } catch (e) {
      if (generation == _generation) {
        if (e is! ApiFailure || !e.unavailable) _remote.clear();
        error = e;
      }
    } finally {
      if (generation == _generation) {
        loading = false;
        _exhaust = false;
        _pending = null;
        _project();
      }
    }
  }

  @override
  void dispose() {
    _closed = true;
    _generation++;
    _debounce?.cancel();
    _notesEvents?.cancel();
    _gradeEvents?.cancel();
    super.dispose();
  }
}
