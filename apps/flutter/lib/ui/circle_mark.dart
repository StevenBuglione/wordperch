import 'package:material_ui/material_ui.dart';

import 'adaptive.dart';
import 'glass_surface.dart';
import 'symbol_view.dart';
import 'wp_glyph.dart';

final _leaving = {Icons.arrow_back_ios_new, Icons.close_rounded};
final _leavingRound = {Icons.close, Icons.chevron_left};
final _solid = {
  Icons.more_horiz,
  Icons.play_arrow,
  Icons.play_arrow_rounded,
  Icons.pause,
  Icons.pause_rounded,
  Icons.stop_rounded,
  Icons.cancel,
};

class CircleMark extends StatelessWidget {
  const CircleMark(
    this.icon,
    this.circle, {
    required this.color,
    this.plain,
    this.filled = false,
    super.key,
  });
  final IconData icon;
  final double circle;
  final double? plain;
  final bool filled;
  final Color color;

  @override
  Widget build(BuildContext context) {
    final display = displayOf(context), phone = display.mobile;
    final held = phone && !display.roomy;
    final glass = held && OnGlass.of(context);
    final (share, weight) = switch (icon) {
      _ when phone && _leaving.contains(icon) => (.76, null),
      _ when (glass || held && filled) && _leavingRound.contains(icon) => (
        .76,
        null,
      ),
      Icons.play_arrow_rounded => (.48, null),
      _ when glass && !_solid.contains(icon) => (.64, SymbolWeight.medium),
      _ => (plain == null ? .5 : plain! / circle, null),
    };
    return WpGlyph(icon, size: circle * share, stem: weight, color: color);
  }
}
