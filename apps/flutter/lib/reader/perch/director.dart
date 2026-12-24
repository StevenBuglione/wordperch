import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';

import '../../data/reading_settings.dart';
import '../../domain/opening_order.dart';
import 'glyphs.dart';
import 'opening.dart';
import 'openings.dart';
import 'pace.dart';
import 'palette.dart';
import 'shapes.dart';
import 'stage.dart';

enum PerchStep { server, fresh, account }

enum PerchGaze { ahead, closer, away }

@immutable
class Spark {
  const Spark(this.letter, this.born, this.x, this.sway, this.turn);
  final String letter;
  final double born, x, sway, turn;
  static const lasts = 1.7;
}

@immutable
class Farewell {
  const Farewell({
    required this.art,
    required this.page,
    required this.top,
    required this.clock,
    required this.dark,
    this.picture,
  });
  final ui.Rect art, page;
  final double top, clock;
  final bool dark;
  final ui.Image? picture;
}

class PerchDirector extends ChangeNotifier {
  PerchDirector(this.settings, {math.Random? random, Opening? opening})
    : _random = random ?? math.Random(),
      _chosen = opening;

  final ReadingSettings? Function() settings;
  final math.Random _random;
  final Opening? _chosen;
  Opening opening = openings.first;
  Stage? _stage;
  PerchStep? step;
  String address = '', reader = '';
  double clock = 0, lean = 0, turn = 0, wrongAt = -9;
  double _leanTo = 0, _turnTo = 0;
  bool onStage = false, still = false, scans = false, plain = false;
  double Function()? _met;
  double _ahead = 0;
  static const _wordsFrom = 1.3;
  List<Spark> sparks = const [];
  final farewell = ValueNotifier<Farewell?>(null);

  Stage stage({required bool dark}) {
    if (_stage case final ready? when ready.palette.dark == dark) return ready;
    _stage?.dispose();
    return _stage = Stage(PerchPalette.of(dark: dark));
  }

  void _strike() {
    if (onStage || farewell.value != null) return;
    _stage?.dispose();
    _stage = null;
  }

  void meet(double Function() clock) => _met = clock;

  void takeOver() {
    final seen = _met;
    _met = null;
    if (seen == null || !onStage || still) return;
    clock = math.max(openingEnd, seen());
    _ahead = clock - _wordsFrom;
    notifyListeners();
  }

  bool get waiting => _met != null;
  double get words => still
      ? clock
      : waiting
      ? _wordsFrom
      : clock - _ahead;
  bool get finished => words >= openingEnd;
  bool get shaking => clock - wrongAt < .75;
  bool get busy =>
      !still &&
      !waiting &&
      (!finished ||
          shaking ||
          sparks.isNotEmpty ||
          (turn - _turnTo).abs() > .001 ||
          (lean - _leanTo).abs() > .004);

  void enter({required bool still}) {
    if (onStage) return;
    onStage = true;
    clock = _ahead = 0;
    wrongAt = -9;
    lean = turn = _leanTo = _turnTo = 0;
    sparks = const [];
    this.still = still;
    if (still) {
      clock = openingEnd;
    } else if (_met case final seen?) {
      clock = math.max(openingEnd, seen());
    } else {
      opening = _chosen ?? _next();
    }
  }

  Opening _next() {
    final settings = this.settings();
    if (settings == null) return openings.first;
    final order = OpeningOrder.read(
      settings.openings,
      openingIds,
    ).next(openingIds, _random);
    settings.rememberOpenings(order.stored);
    return openingNamed(order.shown);
  }

  void leave() {
    onStage = false;
    step = null;
    address = reader = '';
    _strike();
  }

  void rest({required bool still}) {
    if (this.still == still) return;
    this.still = still;
    if (still) {
      clock = openingEnd;
      wrongAt = -9;
      sparks = const [];
      lean = turn = _leanTo = _turnTo = 0;
    }
    notifyListeners();
  }

  void finish() {
    if (finished) return;
    _met = null;
    _ahead = 0;
    clock = math.max(clock, openingEnd);
    notifyListeners();
  }

  void look(PerchGaze gaze) {
    if (gaze != PerchGaze.ahead) finish();
    if (still) return;
    _leanTo = gaze == PerchGaze.closer ? 1 : 0;
    _turnTo = gaze == PerchGaze.away ? 1 : 0;
    notifyListeners();
  }

  void typed([String? letter]) => flurry([letter]);

  void flurry(Iterable<String?> letters, {double every = 0}) {
    if (still || !onStage) return;
    sparks = [
      ...sparks,
      for (final (i, letter) in letters.indexed)
        _spark(letter?.toLowerCase(), clock + i * every),
    ];
    notifyListeners();
  }

  Spark _spark(String? letter, double born) => Spark(
    letter != null && Glyphs.knows(letter)
        ? letter
        : Glyphs.at(_random.nextInt(perchText.length)),
    born,
    (_random.nextDouble() - .5) * 210,
    _random.nextDouble() * 6,
    (_random.nextDouble() - .5) * 2,
  );

  void refuse() {
    finish();
    if (still) return;
    _leanTo = _turnTo = 0;
    wrongAt = clock;
    notifyListeners();
  }

  void advance(double seconds) {
    if (still) return;
    final d = math.min(.05, seconds);
    clock += d;
    turn += within(_turnTo - turn, -d * 2.6, d * 2.6);
    lean += (_leanTo - lean) * (1 - math.exp(-d * 9));
    if ((lean - _leanTo).abs() < .004) lean = _leanTo;
    if (sparks.isNotEmpty) {
      sparks = [
        for (final spark in sparks)
          if (clock - spark.born < Spark.lasts) spark,
      ];
    }
    notifyListeners();
  }

  void bow(Farewell last) {
    if (still) {
      last.picture?.dispose();
      return;
    }
    farewell.value?.picture?.dispose();
    farewell.value = last;
  }

  void bowed() {
    farewell.value?.picture?.dispose();
    farewell.value = null;
    _strike();
  }

  @override
  void dispose() {
    onStage = false;
    bowed();
    farewell.dispose();
    super.dispose();
  }
}
