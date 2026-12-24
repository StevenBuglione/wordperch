import 'dart:ui';

import 'tokens.dart';

class TabRow {
  const TabRow(this.width, this.count);
  final double width;
  final int count;

  static const margin = 4.0;
  static const overlap = 17.6;

  double get pitch => (width - 2 * margin - overlap) / count;
  double get capsule => pitch + overlap;
  double center(double index) => margin + capsule / 2 + pitch * index;
  double indexAt(double x) =>
      ((x - margin - capsule / 2) / pitch).clamp(0.0, count - 1.0);
}

class PhoneTabPlaces {
  const PhoneTabPlaces({
    required this.row,
    required this.full,
    required this.search,
    this.folded = 0,
    this.melt = 0,
    this.presence = 1,
  });

  factory PhoneTabPlaces.open(double width, {required bool search}) {
    final row = search ? width - height - gap : width;
    return PhoneTabPlaces(
      row: Rect.fromLTWH(0, 0, row, height),
      full: row,
      search: search ? Rect.fromLTWH(width - height, 0, height, height) : null,
    );
  }

  static const height = UiSize.bar;
  static const gap = UiSize.barGap;

  final Rect row;
  final Rect? search;
  final double full, folded, melt, presence;
}
