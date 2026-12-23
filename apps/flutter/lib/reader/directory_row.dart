import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/navigation_mark.dart';
import '../ui/wp_glyph.dart';

class DirectoryRow extends StatelessWidget {
  const DirectoryRow(
    this.title,
    this.icon,
    this.open,
    this.divider, {
    super.key,
  });
  final String title;
  final IconData icon;
  final VoidCallback open;
  final bool divider;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Press(
      title,
      open,
      Row(
        children: [
          NavigationMark(icon, tone.ink, 26),
          gap(16),
          Expanded(
            child: Container(
              constraints: const BoxConstraints(minHeight: 58),
              padding: const EdgeInsets.symmetric(vertical: 10),
              decoration: divider
                  ? BoxDecoration(
                      border: Border(
                        bottom: BorderSide(
                          color: tone.ink.withValues(alpha: .18),
                          width: 1 / MediaQuery.devicePixelRatioOf(context),
                        ),
                      ),
                    )
                  : null,
              child: Row(
                children: [
                  Expanded(child: text(title, 20, tracking: -.4)),
                  gap(6),
                  WpGlyph(
                    Icons.chevron_right,
                    size: 21,
                    color: tone == Tones.contrast
                        ? tone.ink
                        : tone.ink.withValues(alpha: .48),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
      radius: 10,
      grow: false,
    );
  }
}
