import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'book_pages.dart';
import 'page_layout.dart';

class PagesBeside extends ChangeNotifier {
  PagesBeside(this.pages);
  final BookPages pages;

  final _ready = <int, PageLayout>{};
  final _missing = <int>{};
  String? _format;
  (int, PageLayout, bool, String?)? _asked;
  int _turn = 0;
  bool _closed = false;

  PageLayout? operator [](int section) => _ready[section];
  bool missing(int section) => _missing.contains(section);

  Future<void> follow(PageLayout here, {bool flowing = false}) async {
    final r = pages.r, section = r.section;
    final asked = (section, here, flowing, pages.format);
    if (_asked == asked) return;
    _asked = asked;
    final turn = ++_turn;
    if (_format != pages.format) _ready.clear();
    _format = pages.format;
    _missing.clear();
    _ready
      ..removeWhere((at, _) => (at - section).abs() > 1)
      ..[section] = here;
    bool current() => !_closed && turn == _turn;
    await Future.wait([
      for (final at in [section + 1, section - 1])
        if (at >= 0 && at < r.edition.chapters.length)
          _prepare(at, current, before: at < section, flowing: flowing),
    ]);
  }

  Future<void> _prepare(
    int at,
    bool Function() current, {
    required bool before,
    required bool flowing,
  }) async {
    final held = _ready[at];
    if (held != null && (!before || _whole(held, flowing))) return;
    try {
      final layout = held ?? await pages.layoutOf(at);
      if (layout == null || !current()) return;
      if (before && !await pages.finish(layout, current, lines: flowing)) {
        return;
      }
      _ready[at] = layout;
      notifyListeners();
    } on Object {
      if (current()) _missing.add(at);
    }
  }

  bool _whole(PageLayout layout, bool flowing) =>
      layout.counted && (!flowing || layout.geometry.complete);

  @override
  void dispose() {
    _closed = true;
    super.dispose();
  }
}
