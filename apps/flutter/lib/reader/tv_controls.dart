import 'dart:async';

import 'package:flutter/foundation.dart';

import '../data/api.dart';
import '../data/bookmarks.dart';
import '../data/progress.dart';
import '../data/reading_settings.dart';
import '../domain/focus_pace.dart';
import '../domain/narration.dart';
import '../domain/page_theme.dart';
import '../domain/text_anchor.dart';
import 'chapter_name.dart';
import 'focus/turn_stage.dart';
import 'i18n/language.dart';
import 'listen_controller.dart';
import 'place_store.dart';
import 'reading_session.dart';
import 'remote/card.dart';

enum PlaceKept { here, saving, notYet }

typedef TvAble = ({
  bool turnPages,
  bool play,
  bool step,
  bool speed,
  bool mode,
  bool goTo,
  bool textSize,
  bool bookmark,
});

typedef TvNow = ({
  String book,
  String title,
  String edition,
  int section,
  String? chapter,
  String href,
  int offset,
  int revision,
  ReadingWay way,
  bool playing,
  num? speed,
  double textSize,
  bool bookmarked,
  PlaceKept kept,
  TvAble able,
});

class TvControls extends ChangeNotifier {
  TvControls(
    this.r, {
    required this.words,
    this.places,
    ListenController? voice,
  }) : _voice = voice {
    r.addListener(_changed);
    places?.addListener(_changed);
    _voice
      ?..addListener(_changed)
      ..atEnd = _ended;
  }

  bool _ended({required bool stops}) => onEnd?.call(stops: stops) ?? false;

  final ReadingSession r;
  final ReaderStrings Function() words;
  final Places? places;
  ListenController? _voice;
  bool Function({bool stops})? onEnd;
  Future<bool>? Function()? settle;
  ValueChanged<TvCard?>? shows;
  bool _carded = false;
  bool get carded => _carded;
  set carded(bool there) {
    if (_carded == there || _closed) return;
    _carded = there;
    notifyListeners();
  }

  int _keeping = 0;
  bool _closed = false;

  static const stride = Duration(seconds: 15);
  static const quicken = 25;

  bool _speaks = false;

  ListenController? get voice => _voice;
  set voice(ListenController? next) {
    if (next == _voice) return;
    _voice
      ?..removeListener(_changed)
      ..atEnd = null;
    _voice = next
      ?..addListener(_changed)
      ..atEnd = _ended;
    if (_speaks && next != null) {
      _speaks = false;
      play();
    }
    _changed();
  }

  void startListening() {
    if (r.original) return;
    _settled(_startListening);
  }

  void _startListening() {
    if (_voice != null && way == ReadingWay.listen) return play();
    _speaks = true;
    if (way != ReadingWay.listen) r.listen();
  }

  void _changed() {
    if (!_closed) notifyListeners();
  }

  ReadingWay get way => r.listening
      ? ReadingWay.listen
      : r.focus
      ? ReadingWay.focus
      : ReadingWay.page;

  bool get playing => switch (way) {
    ReadingWay.focus => r.playing,
    ReadingWay.listen => _voice?.canPause ?? false,
    ReadingWay.page => false,
  };

  num? get speed => switch (way) {
    ReadingWay.focus => r.wpm,
    ReadingWay.listen => _voice?.rate,
    ReadingWay.page => null,
  };

  TvAble get able {
    final page = way == ReadingWay.page;
    final sounds = way == ReadingWay.listen && _voice != null;
    final words = way == ReadingWay.focus;
    return (
      turnPages: page && r.turnPage != null,
      play: words || sounds,
      step: words || sounds,
      speed: sounds || words && !r.playback.voiced,
      mode: !r.original,
      goTo: !r.original,
      textSize: page && !r.original,
      bookmark: places != null && !places!.busy,
    );
  }

  PlaceKept get kept => _keeping > 0
      ? PlaceKept.saving
      : r.changed
      ? PlaceKept.notYet
      : PlaceKept.here;

  TvNow get now => (
    book: r.bookId,
    title: r.book?.title ?? '',
    edition: r.edition.id,
    section: r.section,
    chapter: chapterLine(words(), r),
    href: r.href,
    offset: r.offset,
    revision: r.journal.revision,
    way: way,
    playing: playing,
    speed: speed,
    textSize: r.look.scale,
    bookmarked: bookmarked,
    kept: kept,
    able: able,
  );

  void nextPage() => _turn(true);
  void previousPage() => _turn(false);
  void _turn(bool next) {
    if (way != ReadingWay.page) return;
    if (r.turns.active) {
      return next ? r.turns.go?.call() : r.turns.acts?.leave(TurnChoice.stay);
    }
    final shown = r.visiblePage?.end ?? 0;
    final ends = next && !r.original && shown > 0 && shown >= r.text.length;
    if (ends && _ended(stops: false)) return;
    r.turnPage?.call(next);
  }

  void play() {
    if (!playing) playPause();
  }

  void pause() {
    if (r.turns.active) return r.turns.hold?.call();
    if (playing) playPause();
  }

  void playPause() {
    if (r.turns.active) return r.turns.go?.call();
    playing ? _playPause() : _settled(_playPause);
  }

  void _settled(VoidCallback act) {
    final going = settle?.call();
    if (going == null) return act();
    unawaited(
      going.then((there) {
        if (there && !_closed) act();
      }),
    );
  }

  void _playPause() {
    switch (way) {
      case ReadingWay.focus:
        r.toggle();
      case ReadingWay.listen:
        final voice = _voice;
        if (voice == null) return;
        voice.remaining > 0 ? unawaited(voice.advance()) : voice.toggle();
      case ReadingWay.page:
    }
  }

  void forward() => _step(1);
  void back() => _step(-1);
  void _step(int sign) {
    if (r.turns.active) return;
    _settled(() => _moveBy(sign));
  }

  void _moveBy(int sign) {
    switch (way) {
      case ReadingWay.focus:
        r.sentence(sign);
      case ReadingWay.listen:
        _voice?.step(stride * sign);
      case ReadingWay.page:
    }
  }

  void faster() => _hurry(1);
  void slower() => _hurry(-1);
  void _hurry(int sign) {
    switch (way) {
      case ReadingWay.focus:
        setSpeed(_quickened(sign));
      case ReadingWay.listen:
        final at = listenRates.indexOf(_voice?.rate ?? 1) + sign;
        setSpeed(listenRates[at.clamp(0, listenRates.length - 1)]);
      case ReadingWay.page:
    }
  }

  int _quickened(int sign) {
    final steps = sign > 0 ? r.wpm ~/ quicken : (r.wpm / quicken).ceil();
    return ((steps + sign) * quicken).clamp(FocusPace.minimum, _top);
  }

  int get _top => r.playback.mobilePace ? r.look.phoneTop : r.look.top;

  void setSpeed(num next) {
    switch (way) {
      case ReadingWay.focus:
        if (!r.playback.voiced) r.pace(next.round());
      case ReadingWay.listen:
        _voice?.chooseRate(
          listenRates.reduce(
            (a, b) => (a - next).abs() <= (b - next).abs() ? a : b,
          ),
        );
      case ReadingWay.page:
    }
  }

  void setMode(ReadingWay next) {
    _speaks = false;
    if (next == way || r.original) return;
    next == ReadingWay.listen ? r.listen() : r.mode(next == ReadingWay.focus);
  }

  void turnTo(ReadingWay next) =>
      next == ReadingWay.listen ? startListening() : setMode(next);

  void opensIn(ReadingWay next, {required bool plays}) =>
      plays ? turnTo(next) : setMode(next);

  void swap({required bool goesOn}) {
    if (r.original) return;
    if (way == ReadingWay.listen) {
      setMode(ReadingWay.focus);
      if (goesOn) play();
    } else {
      goesOn ? startListening() : setMode(ReadingWay.listen);
    }
  }

  Future<void> goToChapter(int section) {
    final chapters = r.edition.chapters;
    if (section < 0 || section >= chapters.length) {
      throw const ApiFailure(409, 'invalid_anchor');
    }
    return goTo(chapters[section], 0);
  }

  Future<void> goTo(String href, int offset) async {
    final section = r.edition.chapters.indexOf(href);
    if (section < 0) throw const ApiFailure(409, 'edition_changed');
    final resumes = playing;
    r.turns.clear();
    pause();
    await r.load(section, offset);
    if (resumes && !_closed && r.section >= section) play();
  }

  void largerText() => _resize(1);
  void smallerText() => _resize(-1);
  void _resize(int sign) {
    final now = r.look.scale, sizes = SizeSteps.page;
    final next = sign > 0 ? sizes.larger(now) : sizes.smaller(now);
    if (next != null) setTextSize(next);
  }

  void setTextSize(double scale) {
    final stops = SizeSteps.page.stops;
    final next = scale.clamp(stops.first, stops.last);
    r.restyle((look) => look.choose('textScale', next.toStringAsFixed(2)));
  }

  List<Bookmark> get _marks {
    final page = way == ReadingWay.page ? r.visiblePage : null;
    return [
      for (final mark in places?.items ?? const <Bookmark>[])
        if (mark.href == r.href &&
            (mark.offset == r.offset ||
                page != null &&
                    mark.offset >= page.start &&
                    mark.offset < page.end))
          mark,
    ];
  }

  bool get bookmarked => _marks.isNotEmpty;

  Future<void> bookmark({required bool on}) async {
    final places = this.places;
    if (places == null || on == bookmarked) return;
    final at = r.offset;
    if (!validOffsets(r.text, at, at)) return;
    await places.togglePage(_marks, (
      href: r.href,
      offset: at,
      excerpt: bookmarkExcerpt(r.text, at),
    ));
    if (places.error case final Exception error) throw error;
  }

  Future<Checkpoint> keepPlace() async {
    _keeping++;
    _changed();
    try {
      final journal = r.journal;
      if (journal.saved == null && journal.initial == null) r.changed = true;
      if (!await r.save()) {
        if (journal.begun) throw const ApiFailure(409, 'place_changed');
        journal.acceptRevision();
        r.changed = true;
        if (!await r.save()) throw const ApiFailure(409, 'place_changed');
      }
      if (await r.unsent) throw const ApiFailure(0, 'not_saved');
      final kept = journal.saved ?? journal.initial;
      if (kept == null) throw const ApiFailure(0, 'not_saved');
      return kept;
    } finally {
      _keeping--;
      _changed();
    }
  }

  @override
  void dispose() {
    _closed = true;
    onEnd = null;
    settle = null;
    r.removeListener(_changed);
    places?.removeListener(_changed);
    _voice?.removeListener(_changed);
    super.dispose();
  }
}
