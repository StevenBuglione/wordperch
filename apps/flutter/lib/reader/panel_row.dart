import 'package:flutter/material.dart';
import '../kit.dart';
import 'components.dart';

/// Preserve ListTile semantics, shortcuts and touch targets. On TV, show
/// where Select goes independently of the check on the current chapter.
class PanelRow extends StatelessWidget {
  const PanelRow(this.tile, {super.key});
  final ListTile tile;
  @override
  Widget build(BuildContext context) {
    if (!displayOf(context).couch) return tile;
    final color = Tones.of(context).accent;
    return Focus(
      canRequestFocus: false,
      skipTraversal: true,
      includeSemantics: false,
      child: Builder(
        builder: (c) {
          final focused = Focus.of(c).hasFocus;
          final theme = Theme.of(c);
          return AnimatedContainer(
            curve: curve,
            duration: motion(c, 140),
            foregroundDecoration: BoxDecoration(
              borderRadius: BorderRadius.circular(18),
              border: Border.all(
                color: focused ? color : Colors.transparent,
                width: AccessScope.of(c)?.boldRing == true ? 5 : 4,
              ),
            ),
            child: ListTileTheme.merge(
              minTileHeight: 78,
              selectedColor: color,
              titleTextStyle: theme.textTheme.titleLarge?.copyWith(
                fontSize: 25,
              ),
              subtitleTextStyle: theme.textTheme.bodyLarge?.copyWith(
                fontSize: 20,
              ),
              shape: RoundedRectangleBorder(
                borderRadius: BorderRadius.circular(18),
              ),
              child: tile,
            ),
          );
        },
      ),
    );
  }
}
