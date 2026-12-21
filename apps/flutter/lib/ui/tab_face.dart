import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../presets.dart';
import 'wp_glyph.dart';

class TabIcon extends StatelessWidget {
  const TabIcon(this.icon, this.selected, this.short, {super.key});
  final IconData icon;
  final bool selected, short;
  @override
  Widget build(BuildContext context) => Container(
    width: short ? 56 : 68,
    height: 42,
    decoration: pane(
      fill: selected
          ? Tones.of(context).ink.withValues(alpha: .085)
          : Colors.transparent,
    ),
    child: WpGlyph(
      icon,
      size: 22,
      color: Tones.of(context).resolve(
        selected
            ? white
            : Tones.of(context).isDark
            ? const Color(0xffa1a1a6)
            : muted,
      ),
    ),
  );
}

class TabText extends StatelessWidget {
  const TabText(this.d, this.label, this.selected, {super.key});
  final Display d;
  final String label;
  final bool selected;
  @override
  Widget build(BuildContext context) => Container(
    height: d.couch ? 60 : 46,
    padding: EdgeInsets.symmetric(
      horizontal: d.couch
          ? 37
          : d.narrow
          ? 12
          : 21.5,
    ),
    child: Column(
      mainAxisAlignment: MainAxisAlignment.center,
      children: [
        const Spacer(),
        text(
          label,
          d.couch
              ? 26
              : d.narrow
              ? 15
              : 17,
          weight: selected ? FontWeight.w600 : FontWeight.w500,
          color: selected ? white : muted,
        ),
        const Spacer(),
        Container(
          width: d.couch ? 36 : 24,
          height: d.couch ? 4 : 2,
          color: selected ? Tones.of(context).accent : Colors.transparent,
        ),
      ],
    ),
  );
}
