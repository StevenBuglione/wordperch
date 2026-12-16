import '../data/offline/note_overlay.dart';
import 'dart:async';
import 'package:flutter/foundation.dart';
import '../data/api.dart';
import '../data/notebook.dart';
import '../domain/study_entry.dart';

enum NoteFilter {
  all('All notes'),
  highlight('Highlights'),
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
    _notesEvents = repository.notes.queue?.events.listen((_) => _project());
  }
  final Notebook repository;
  final _remote = <String, Json>{};
  void _project() {
    _notes.clear();
    _search.clear();
    final visible =
        repository.notes.queue?.overNotebook(_remote.values) ?? _remote.values;
    for (final n in visible) {
      final id = n['id'] as String;
      _notes[id] = n;
      _search[id] = [
        n['title'],
        n['bookTitle'],
        n['chapter'],
        n['quote'],
        n['body'],
      ].whereType<String>().join(' ').toLowerCase();
    }
    notifyListeners();
  }

  final _notes = <String, Json>{};
  final _search = <String, String>{};
  Json? _cursor;
  bool more = true, loading = false;
  Object? error;
  int _generation = 0;
  Timer? _debounce;
  String _query = '';
  NoteFilter filter = NoteFilter.all;
  String? book;
  bool get filtering =>
      _query.isNotEmpty || filter != NoteFilter.all || book != null;
  List<String> get books =>
      _notes.values.map((e) => e['bookTitle'] as String).toSet().toList()
        ..sort();
  String? get exportBook {
    if (book == null || more || error != null) return null;
    final ids = _notes.values
        .where((n) => n['bookTitle'] == book)
        .map((n) => n['bookId'])
        .toSet();
    return ids.length == 1 ? ids.single as String? : null;
  }

  List<Json> get due =>
      _notes.values.where(isDue).toList()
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
  List<Json> get visible {
    final words = _query.split(RegExp(r'\s+'));
    return _notes.values.where((n) {
      if (book != null && n['bookTitle'] != book) return false;
      if (!words.every(_search[n['id']]!.contains)) return false;
      return switch (filter) {
        NoteFilter.all => true,
        NoteFilter.highlight => n['kind'] == 'highlight',
        NoteFilter.study =>
          n['kind'] == null ||
              n['kind'] == 'study' ||
              StudyEntry.parse(n['body'] as String).format != EntryFormat.note,
        NoteFilter.due => isDue(n),
        NoteFilter.unplaced => n['placement'] == 'review',
      };
    }).toList();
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

  void narrow(NoteFilter kind, String? title) {
    filter = kind;
    book = title;
    notifyListeners();
    if (filtering) unawaited(load(all: true));
  }

  void reset() {
    _generation++;
    _exhaust = false;
    _remote.clear();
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
        for (final n in page.entries) {
          _remote[n['id'] as String] = n;
        }
        _cursor = page.entries.lastOrNull;
        more = page.more;
        if (more) _project();
      } while (more && (_exhaust || filtering) && generation == _generation);
    } catch (e) {
      if (generation == _generation) error = e;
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
    _generation++;
    _debounce?.cancel();
    _notesEvents?.cancel();
    _gradeEvents?.cancel();
    super.dispose();
  }
}
