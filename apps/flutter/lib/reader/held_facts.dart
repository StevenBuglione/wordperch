import 'package:flutter/widgets.dart';

import 'held_book.dart' show HeldMove;

abstract interface class HeldPlace {
  Size get bar;
  Rect get card;
  Rect within(Rect slot);
}

typedef HeldHand = ({
  Key head,
  Animation<double> shown,
  double across,
  Offset Function(double shown) settle,
  VoidCallback open,
  ValueChanged<HeldMove> choose,
  ValueChanged<VoidCallback> leave,
});

abstract interface class HeldFacts {
  String get title;
  bool get offers;
  HeldPlace get seat;
  Widget cover();
  Widget card(HeldHand hand);
}
