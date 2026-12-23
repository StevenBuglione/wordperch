import 'package:flutter/widgets.dart';

class CoverTint {
  const CoverTint(this.start, this.end, this.light);
  final Color start, end;
  final bool light;

  static CoverTint lerp(CoverTint a, CoverTint b, double t) => CoverTint(
    Color.lerp(a.start, b.start, t)!,
    Color.lerp(a.end, b.end, t)!,
    b.light,
  );

  @override
  bool operator ==(Object other) =>
      other is CoverTint &&
      other.start == start &&
      other.end == end &&
      other.light == light;

  @override
  int get hashCode => Object.hash(start, end, light);
}
