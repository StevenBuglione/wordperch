import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'book_pages.dart';
import 'page_layout.dart';

class PagesBeside extends ChangeNotifier {
  PagesBeside(this.pages);
  final BookPages pages;

  final _ready = <int, PageLayout>{};
  String? _format;
  int _turn = 0;
  bool _closed = false;

  PageLayout? operator [](int section) => _ready[section];

  Future<void> follow(PageLayout here) async {
    final r = pages.r, section = r.section, turn = ++_turn;
    if (_format != pages.format) _ready.clear();
    _format = pages.format;
    _ready
      ..removeWhere((at, _) => (at - section).abs() > 1)
      ..[section] = here;
    bool current() => !_closed && turn == _turn;
    for (final at in [section + 1, section - 1]) {
      if (at < 0 || at >= r.edition.chapters.length || _ready[at] != null) {
        continue;
      }
      try {
        final layout = await pages.layoutOf(at);
        if (layout == null || !current()) return;
        if (at < section && !await pages.finish(layout, current)) return;
        _ready[at] = layout;
        notifyListeners();
      } on Object {
        if (!current()) return;
      }
    }
  }

  @override
  void dispose() {
    _closed = true;
    super.dispose();
  }
}
