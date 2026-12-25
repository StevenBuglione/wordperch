import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:uuid/uuid.dart';

import '../data/bookmarks.dart';
import '../data/notes.dart';
import '../domain/print_layout.dart';
import '../domain/text_anchor.dart';
import 'places.dart';
import 'reading_session.dart';

class PrintController extends ChangeNotifier {
  PrintController(this.reader, this.places, this.notes, this.book) {
    page = layout
        .pageOf(reader.href, reader.offset)
        .clamp(0, layout.pages.length - 1);
    if (layout.hasText) unawaited(_loadNotes());
  }
  final ReadingSession reader;
  final Places places;
  final Annotations notes;
  final String book;
  PrintLayout get layout => reader.print!;
  late int page;
  int jump = 0;
  double depth = 0, zoom = 1;
  bool preferFullPage = false, bars = true, end = false;
  bool? _fit;
  bool get fit => _fit ?? preferFullPage;
  bool _disposed = false;
  Timer? saveTimer;
  List<Annotation> highlights = [];
  List<Bookmark> get here => places.items
      .where((b) => layout.pageOf(b.href, b.offset) == page)
      .toList();
  List<List<int>>? _views;
  bool? _two;
  List<List<int>> views(bool two) {
    if (_two != two) {
      _two = two;
      _views = layout.views(two);
    }
    return _views!;
  }

  void toggleBars() {
    bars = !bars;
    notifyListeners();
  }

  void toggleFit() {
    _fit = !fit;
    zoom = 1;
    notifyListeners();
  }

  void scale(double value) {
    if (value == zoom) return;
    zoom = value;
    notifyListeners();
  }

  void to(
    int index, {
    double at = 0,
    bool scrolling = false,
    bool keepsZoom = false,
  }) {
    if (_disposed || index < 0 || index >= layout.pages.length) return;
    depth = at;
    if (!scrolling) {
      jump++;
      if (!keepsZoom) zoom = 1;
    }
    if (page == index && !end && scrolling) return;
    end = false;
    if (page != index) {
      page = index;
      reader.printedPosition(page);
      saveTimer?.cancel();
      saveTimer = Timer(const Duration(milliseconds: 1500), _save);
    }
    notifyListeners();
  }

  Future<bool> _save() async {
    try {
      return await reader.save();
    } on Object catch (_) {
      return false;
    }
  }

  Future<void> finish() async {
    if (_disposed || end || !layout.comic) return;
    to(layout.pages.length - 1);
    saveTimer?.cancel();
    end = true;
    bars = true;
    notifyListeners();
    if (!await _save() || _disposed || !end) return;
    try {
      await reader.journal.progress.complete(layout.pages.last.href, 'page');
    } on Object catch (_) {}
  }

  Future<void> toggleMark() async {
    final index = page, position = depth, old = here;
    final words = layout.hasText && old.isEmpty
        ? await reader.images.words(index, layout.pages[index].href)
        : <PrintedWord>[];
    if (!_disposed) {
      await places.togglePage(
        old,
        markOn(layout, index, layout.comic ? 0 : position, words),
      );
    }
    final failure = places.error;
    if (failure is Error) throw failure;
    if (failure is Exception) throw failure;
    if (failure != null) throw StateError(failure.toString());
  }

  Future<void> _loadNotes() async {
    try {
      final saved = await notes.all(book);
      if (_disposed) return;
      highlights = {
        for (final note in [...saved, ...highlights]) note.id: note,
      }.values.toList();
      notifyListeners();
    } on Object catch (_) {}
  }

  Future<void> highlight(int index, ReadRange range) async {
    final href = layout.pages[index].href;
    final source = await reader.editions.chapter(reader.edition, href);
    if (_disposed) return;
    final saved = await notes.create(
      book,
      href: href,
      text: source,
      start: range.start,
      end: range.end,
      body: '',
      id: const Uuid().v4(),
      chapter: reader.edition.chapters.indexOf(href) + 1,
    );
    if (_disposed) return;
    highlights = [...highlights, saved];
    notifyListeners();
  }

  @override
  void dispose() {
    _disposed = true;
    saveTimer?.cancel();
    super.dispose();
  }
}
