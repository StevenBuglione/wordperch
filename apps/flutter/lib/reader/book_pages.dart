import 'dart:async';
import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../domain/page_numbers.dart';
import '../domain/printed_chapters.dart';
import 'page_layout.dart';
import 'reading_session.dart';

class BookPages extends ChangeNotifier {
  BookPages(this.r) {
    r.addListener(_moved);
  }
  final ReadingSession r;

  static const _layoutRules = 1;
  static const _slice = Duration(microseconds: 2500);
  static const _rest = Duration(milliseconds: 12);
  static const _glance = Duration(milliseconds: 60);
  static const _lasting = Duration(seconds: 3);
  static const _settle = Duration(milliseconds: 1500);

  final asked = ChangeSignal();
  void scrub() => asked.send();

  final _jump = JumpBack();
  final _counts = <int, int>{};
  final _starts = <int, List<int>>{};
  final _wanted = <int>{};
  PageLayout? _layout;
  PageNumbers? _numbers;
  BookPage? _place;
  String? _format;
  double _letters = 700;
  int _section = -1, _turn = 0;
  final _timers = <Timer>{};
  bool _closed = false, _announced = false, _ended = false;

  String? get format => _format;
  PageNumbers? get numbers => _numbers;
  BookPage? get place => _place;
  BookPage? get cameFrom => _jump.from;
  int? get number => _placed((numbers, at) => numbers.numberOf(at));
  int? get leftInChapter => _placed(
    (numbers, at) => switch (_chapterEnd) {
      final to? => numbers.leftUntil(at, _lastPage(numbers, to).page),
      null => numbers.leftIn(at),
    },
  );
  BookPoint? get _chapterEnd => r.printed?.at(r.section, r.offset)?.to;

  ({BookPage page, bool counted}) _lastPage(PageNumbers numbers, BookPoint to) {
    final (:section, :offset) = to;
    if (offset <= 0) {
      return (
        page: numbers.lastBefore(section),
        counted: _counts.containsKey(section - 1),
      );
    }
    final index = _endIndex(section, offset);
    final page = index ?? (offset / numbers.lettersPerPage).floor();
    return (page: (section: section, index: page), counted: index != null);
  }

  int? _endIndex(int section, int offset) {
    final layout = _layout;
    if (section == _section && layout != null && layout.counted) {
      return layout.indexOf(offset - 1);
    }
    final starts = _starts[section];
    if (starts == null) {
      if (_counts.containsKey(section) && _wanted.add(section)) {
        unawaited(_learn(section));
      }
      return null;
    }
    final after = starts.indexWhere((start) => start >= offset);
    return (after < 0 ? starts.length : after) - 1;
  }

  bool get ending =>
      r.look.paged &&
      r.section + 1 == r.edition.chapters.length &&
      r.text.isNotEmpty &&
      r.offset >= r.text.length;
  bool get chapterCounted {
    final to = _chapterEnd, numbers = _numbers;
    if (to == null || numbers == null) return _counts.containsKey(r.section);
    for (var i = r.section; i < to.section; i++) {
      if (!_counts.containsKey(i)) return false;
    }
    return _lastPage(numbers, to).counted;
  }

  int? _placed(int Function(PageNumbers numbers, BookPage at) read) =>
      switch ((_numbers, _place)) {
        (final numbers?, final place?) => read(numbers, place),
        _ => null,
      };

  void follow(PageLayout layout) {
    if (_closed || identical(layout, _layout)) return;
    final format = _formatOf(layout);
    if (format != _format) {
      _format = format;
      _starts.clear();
      _counts
        ..clear()
        ..addAll(_remembered(format));
      _jump.forget();
      _numbers = null;
    }
    _layout = layout;
    _section = r.section;
    _turn++;
    if (_numbers == null) _estimate();
    _look();
    unawaited(_countAll(layout));
  }

  void _moved() {
    if (r.focus || r.listening) return _jump.lookAway();
    _look();
  }

  void _look() {
    final layout = _layout, numbers = _numbers;
    if (_closed ||
        layout == null ||
        numbers == null ||
        _section != r.section ||
        !identical(layout.source, r.text)) {
      return;
    }
    final place = (section: r.section, index: layout.indexOf(r.offset));
    final before = _jump.from, moved = place != _place;
    _place = place;
    _jump.see(place, numbers);
    final ended = _ended;
    _ended = ending;
    if (moved || before != _jump.from || ended != _ended) _announce();
  }

  void _announce() {
    if (_announced || _closed) return;
    _announced = true;
    scheduleMicrotask(() {
      _announced = false;
      if (!_closed) notifyListeners();
    });
  }

  void _estimate() {
    _numbers = PageNumbers(
      lengths: [
        for (final href in r.edition.chapters) r.edition.lengthOf(href) ?? 0,
      ],
      counts: Map.of(_counts),
      lettersPerPage: _letters,
    );
  }

  Future<void> _wait(Duration time) {
    final done = Completer<void>();
    late final Timer timer;
    timer = Timer(time, () {
      _timers.remove(timer);
      done.complete();
    });
    _timers.add(timer);
    return done.future;
  }

  Future<bool> finish(
    PageLayout layout,
    bool Function() current, {
    bool lines = false,
  }) async {
    bool done() => layout.counted && (!lines || layout.geometry.complete);
    var moved = Duration.zero;
    while (!done()) {
      final moving = SchedulerBinding.instance.transientCallbackCount > 0;
      moved = moving ? moved + _glance : Duration.zero;
      if (moving && moved < _lasting) {
        await _wait(_glance);
      } else {
        final watch = Stopwatch()..start();
        while (!done() && watch.elapsed < _slice) {
          layout.counted ? layout.geometry.extend() : layout.countPage();
        }
        await _wait(moving ? _glance : _rest);
      }
      if (!current()) return false;
    }
    return true;
  }

  Future<void> _countAll(PageLayout layout) async {
    final turn = _turn, here = _section;
    bool current() => !_closed && turn == _turn;
    await _wait(Duration.zero);
    if (!current() || !await finish(layout, current)) return;
    if (!_counts.containsKey(here)) {
      _letters = layout.lettersPerPage ?? _letters;
      _counts[here] = layout.count;
      _estimate();
      _announce();
    }
    if (_numbers?.exact ?? false) return;
    await _wait(_settle);
    try {
      for (var i = 0; i < r.edition.chapters.length && current(); i++) {
        if (_counts.containsKey(i)) continue;
        final other = await layoutOf(i);
        if (other == null || !current()) return;
        if (!await finish(other, current)) return;
        _counts[i] = other.count;
        _starts[i] = other.starts;
      }
    } on Object {
      return;
    }
    if (!current()) return;
    _estimate();
    _announce();
    _remember();
  }

  int? pageOf(int section, [int offset = 0]) {
    final numbers = _numbers;
    if (numbers == null || !numbers.exact) return null;
    if (offset <= 0) return numbers.firstOf(section);
    final layout = _layout;
    if (section == _section && layout != null) {
      return numbers.firstOf(section) + layout.indexOf(offset);
    }
    final starts = _starts[section];
    if (starts != null) {
      final after = starts.indexWhere((start) => start > offset);
      return numbers.firstOf(section) + (after < 0 ? starts.length : after) - 1;
    }
    if (_wanted.add(section)) unawaited(_learn(section));
    return null;
  }

  int offsetAt(BookPage place) {
    final (:section, :index) = place;
    if (_starts[section]?.elementAtOrNull(index) case final known?) {
      return known;
    }
    final numbers = _numbers;
    return numbers == null
        ? 0
        : numbers.lengths[section] * index ~/ numbers.pagesIn(section);
  }

  Future<void> _learn(int section) async {
    final format = _format;
    bool current() => !_closed && format == _format;
    try {
      final layout = await layoutOf(section);
      if (layout == null || !await finish(layout, current)) return;
      if (!current()) return;
      _starts[section] = layout.starts;
      _announce();
    } on Object {
      return;
    } finally {
      _wanted.remove(section);
    }
  }

  Future<PageLayout?> layoutOf(int section) async {
    final layout = _layout;
    if (layout == null) return null;
    if (section == _section) return layout;
    final (source, markup) = await r.peek(section);
    return layout.like(source, markup);
  }

  Future<void> open(int number) async {
    final numbers = _numbers;
    if (numbers == null) return;
    final target = numbers.at(number);
    final layout = await layoutOf(target.section);
    if (layout == null || _closed) return;
    final exact = _counts.containsKey(target.section);
    final index = exact
        ? target.index
        : layout.indexOf(
            layout.near(target.index / numbers.pagesIn(target.section)),
          );
    await _go((section: target.section, index: index), layout);
  }

  Future<void> goBack() async {
    final target = _jump.from;
    if (target == null) return;
    final layout = await layoutOf(target.section);
    if (layout == null || _closed) return;
    _jump.used();
    await _go(target, layout);
  }

  Future<void> _go(BookPage target, PageLayout layout) async {
    final offset = layout.startOf(target.index);
    if (target.section == r.section) {
      r.seek(offset);
    } else {
      await r.load(target.section, offset);
    }
  }

  String _formatOf(PageLayout layout) {
    final style = layout.style, size = layout.size;
    final parts = [
      _layoutRules,
      r.edition.id,
      style.fontFamily,
      style.fontSize,
      style.height,
      style.fontWeight?.value,
      style.letterSpacing,
      style.wordSpacing,
      layout.scaler.scale(style.fontSize!),
      size.width,
      size.height,
      layout.shape?.spacing,
      layout.justify,
      r.letters.arrived ? 'italic' : 'slanted',
    ];
    return sha256.convert(utf8.encode(parts.join('|'))).toString();
  }

  Map<int, int> _remembered(String format) {
    final [saved, ...counts] = (r.look.pageCounts ?? '').split(',');
    if (saved != format || counts.length != r.edition.chapters.length) {
      return const {};
    }
    final numbers = counts.map(int.tryParse).toList();
    return numbers.any((n) => n == null || n < 1)
        ? const {}
        : {for (final (i, n) in numbers.indexed) i: n!};
  }

  void _remember() {
    r.look.pageCounts = [
      _format,
      for (var i = 0; i < _counts.length; i++) _counts[i],
    ].join(',');
  }

  @override
  void dispose() {
    _closed = true;
    for (final timer in _timers) {
      timer.cancel();
    }
    r.removeListener(_moved);
    asked.dispose();
    super.dispose();
  }
}

class ChangeSignal extends ChangeNotifier {
  void send() => notifyListeners();
}
