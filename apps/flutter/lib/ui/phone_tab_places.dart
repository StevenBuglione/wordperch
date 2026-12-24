import 'dart:math' as math;
import 'dart:ui';

import 'tokens.dart';

class TabRow {
  factory TabRow(double width, List<double> labels) {
    final inner = width - 2 * margin;
    final wanted = [
      for (final label in labels) math.max(least, label + beside),
    ];
    final total = wanted.fold(0.0, (sum, tab) => sum + tab);
    final joints = wanted.length - 1;
    final shared = joints < 1
        ? 0.0
        : ((total - inner) / joints).clamp(0.0, overlap * inner);
    final spare = (inner - total + shared * joints) / wanted.length;
    final centers = <double>[], capsules = <double>[];
    var start = margin;
    for (final tab in wanted) {
      final wide = tab + spare;
      capsules.add(wide);
      centers.add(start + wide / 2);
      start += wide - shared;
    }
    return TabRow._(width, centers, capsules);
  }
  const TabRow._(this._width, this._centers, this._capsules);

  static const margin = 4.0, least = 83.7, beside = 43.5, overlap = .072;

  final double _width;
  final List<double> _centers, _capsules;

  static double _between(List<double> values, double index) {
    if (values.length < 2) return values.first;
    final from = index.floor().clamp(0, values.length - 2);
    return values[from] + (values[from + 1] - values[from]) * (index - from);
  }

  double center(double index) => _between(_centers, index);
  double capsule(double index) => _between(_capsules, index);

  (double, double) touch(int index) => (
    index == 0 ? 0 : (_centers[index - 1] + _centers[index]) / 2,
    index == _centers.length - 1
        ? _width
        : (_centers[index] + _centers[index + 1]) / 2,
  );

  double indexAt(double x) {
    if (x <= _centers.first) return 0;
    for (var i = 1; i < _centers.length; i++) {
      final (from, to) = (_centers[i - 1], _centers[i]);
      if (x <= to) return i - 1 + (x - from) / (to - from);
    }
    return _centers.length - 1;
  }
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
