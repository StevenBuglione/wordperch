import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoActivityIndicator;
import 'package:material_ui/material_ui.dart';

import '../motion.dart';
import '../press.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'look.dart';

class LeafButton extends StatelessWidget {
  const LeafButton(
    this.label,
    this.icon,
    this.run, {
    this.held,
    this.main = false,
    this.busy = false,
    super.key,
  });
  final bool main, busy;
  final String label;
  final IconData? icon;
  final VoidCallback run;
  final VoidCallback? held;

  @override
  Widget build(BuildContext context) {
    final look = LeafLook.of(context), solid = main && !busy;
    final ink = solid ? look.card : look.ink;
    return Press(
      label,
      busy ? () {} : run,
      onLongPress: held,
      feel: true,
      Container(
        constraints: const BoxConstraints(minHeight: 52),
        padding: const EdgeInsets.symmetric(horizontal: 22, vertical: 13),
        alignment: Alignment.center,
        decoration: BoxDecoration(
          color: solid ? look.ink : look.raised,
          borderRadius: BorderRadius.circular(30),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: 8,
          children: [
            if (busy) CupertinoActivityIndicator(color: ink, radius: 9),
            if (icon case final mark?) WpGlyph(mark, size: 20, color: ink),
            Flexible(
              child: Text(
                label,
                textScaler: MediaQuery.textScalerOf(
                  context,
                ).clamp(maxScaleFactor: 1.6),
                textAlign: TextAlign.center,
                style: type(
                  17,
                  weight: solid && look.dark
                      ? FontWeight.w700
                      : FontWeight.w600,
                  color: ink,
                  tracking: -.3,
                  height: 1.2,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class Arrive extends StatelessWidget {
  const Arrive({required this.child, super.key});
  final Widget child;

  @override
  Widget build(BuildContext context) => AnimatedSwitcher(
    duration: motion(context, 420),
    switchInCurve: curve,
    switchOutCurve: Curves.easeInCubic,
    layoutBuilder: (now, before) =>
        Stack(alignment: Alignment.topLeft, children: [...before, ?now]),
    child: child,
  );
}

class Grow extends StatelessWidget {
  const Grow(this.time, {required this.child, super.key});
  final int time;
  final Widget child;

  @override
  Widget build(BuildContext context) => MediaQuery.disableAnimationsOf(context)
      ? child
      : AnimatedSize(
          duration: motion(context, time),
          curve: curve,
          alignment: Alignment.topCenter,
          child: child,
        );
}
