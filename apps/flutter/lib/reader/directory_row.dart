import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/navigation_mark.dart';
import '../ui/wp_glyph.dart';

class DirectoryRow extends StatelessWidget {
  const DirectoryRow(
    this.title,
    this.icon,
    this.open,
    this.divider, {
    this.compact = false,
    super.key,
  });
  final String title;
  final IconData icon;
  final VoidCallback open;
  final bool divider, compact;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Press(
      title,
      open,
      Row(
        children: [
          NavigationMark(icon, tone.ink, compact ? 22 : 26),
          gap(16),
          Expanded(
            child: Container(
              constraints: BoxConstraints(minHeight: compact ? 50 : 58),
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
                  Expanded(
                    child: text(
                      title,
                      compact ? 17 : 20,
                      tracking: compact ? -.3 : -.4,
                      lines: compact ? 2 : null,
                    ),
                  ),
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
      radius: onPhone(context, UiCorner.cell, 10),
      grow: false,
    );
  }
}
