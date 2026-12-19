import 'package:flutter/material.dart';

import 'glass_surface.dart';
import 'motion.dart';
import 'navigation_mark.dart';
import 'press.dart';
import 'tones.dart';
import 'typography.dart';

typedef GlassTabItem = ({
  String title,
  IconData icon,
  VoidCallback open,
  FocusNode? focus,
});

class GlassTabs extends StatelessWidget {
  const GlassTabs({
    super.key,
    required this.tabs,
    required this.index,
    required this.phone,
    required this.tv,
    required this.labels,
  });
  final List<GlassTabItem> tabs;
  final int index;
  final bool phone, tv, labels;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final size = MediaQuery.textScalerOf(context).scale(1);
    final height = tv
        ? 68.0
        : phone && labels
        ? 54.0
        : 48.0;
    final width = tv
        ? 164.0
        : labels && !phone
        ? 110.0
        : 52.0;
    return LayoutBuilder(
      builder: (context, box) {
        final compact =
            !tv && !phone && (size > 1.3 || box.maxWidth < tabs.length * 98);
        final barWidth = phone
            ? box.maxWidth
            : (width * tabs.length + 8).clamp(0.0, box.maxWidth);
        final unit = (barWidth - 8) / tabs.length;
        Widget item(int n) {
          final tab = tabs[n], on = n == index;
          final icon = phone || compact || !labels || tab.icon == Icons.search;
          final color = on ? GlassSurface.selection(context) : tone.ink;
          final title = FittedBox(
            fit: BoxFit.scaleDown,
            child: text(
              tab.title,
              phone
                  ? 10.5
                  : tv
                  ? 24
                  : 16,
              bold: true,
              tracking: phone ? -.18 : -.3,
              color: color,
              lines: 1,
            ),
          );
          return Semantics(
            selected: on,
            child: Press(
              tab.title,
              tab.open,
              SizedBox(
                width: unit,
                height: height,
                child: Column(
                  mainAxisAlignment: MainAxisAlignment.center,
                  spacing: 2,
                  children: [
                    if (icon) NavigationMark(tab.icon, color, tv ? 30 : 23),
                    if (!icon || phone && labels)
                      Padding(
                        padding: const EdgeInsets.symmetric(horizontal: 2),
                        child: title,
                      ),
                  ],
                ),
              ),
              first: tv && on,
              focusNode: tab.focus,
              grow: false,
            ),
          );
        }

        return SizedBox(
          width: barWidth,
          child: GlassSurface(
            child: Padding(
              padding: const EdgeInsets.all(4),
              child: Stack(
                children: [
                  if (index >= 0)
                    AnimatedPositionedDirectional(
                      duration: motion(context, 285),
                      curve: Curves.easeOutCubic,
                      start: index * unit,
                      top: 0,
                      height: height,
                      width: unit,
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          borderRadius: BorderRadius.circular(80),
                          color: tone == Tones.paper
                              ? Colors.white
                              : const Color(0x8004070d),
                          border: Border.all(
                            color: tone.ink.withValues(alpha: .12),
                            width: .7,
                          ),
                        ),
                      ),
                    ),
                  Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [for (int i = 0; i < tabs.length; i++) item(i)],
                  ),
                ],
              ),
            ),
          ),
        );
      },
    );
  }
}
