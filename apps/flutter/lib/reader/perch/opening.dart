import 'package:flutter/foundation.dart';

import 'stage.dart';

@immutable
class Entry {
  const Entry({
    this.birdFades,
    this.flash,
    this.dip,
    this.dipDepth = .05,
    this.bookOpens = .18,
    this.pagesFlutter = true,
  });
  final (double, double)? birdFades;
  final double? flash, dip;
  final double dipDepth, bookOpens;
  final bool pagesFlutter;
}

@immutable
class Pose {
  const Pose({
    this.shown = 1,
    this.x = 0,
    this.y = 0,
    this.turn = 0,
    this.lean = 0,
    this.wide = 1,
    this.tall = 1,
    this.wings = 0,
    this.beat = 0,
    this.behindBook = false,
  });
  final double shown, x, y, turn, lean, wide, tall, wings, beat;
  final bool behindBook;
}

abstract class Opening {
  const Opening();
  String get id;
  Entry get entry;
  Pose? pose(double t) => null;
  double glow(double t) => 1;
  double rays(double t) => 1;
  double blink(double t) => t % 5.3;
  void moveBook(Stage stage, double t) {}
  void lettersBehind(Stage stage, double t, double birdShown) {}
  void behindBook(Stage stage, double t) {}
  void beforeBird(Stage stage, double t) {}
  void afterBird(Stage stage, double t) {}
  void lettersInFront(Stage stage, double t, double birdShown) {}
  void last(Stage stage, double t) {}
}
