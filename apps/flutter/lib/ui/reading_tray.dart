import 'package:flutter/material.dart';

import 'actions.dart';
import 'adaptive.dart';
import 'glass_surface.dart';
import 'motion.dart';
import 'tones.dart';
import 'typography.dart';

Future<void> showReadingTray(BuildContext context, Widget content) {
  final duration = motion(context, 320);
  return showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    useSafeArea: true,
    elevation: 0,
    showDragHandle: false,
    backgroundColor: Colors.transparent,
    barrierColor: const Color(0x44000000),
    sheetAnimationStyle: AnimationStyle(
      duration: duration,
      reverseDuration: motion(context, 245),
    ),
    constraints: BoxConstraints(maxWidth: displayOf(context).short ? 760 : 540),
    builder: (context) => SafeArea(
      minimum: const EdgeInsets.fromLTRB(10, 4, 10, 10),
      child: GlassSurface(
        radius: 32,
        child: Material(
          color: Tones.of(context).raised.withValues(alpha: .34),
          child: content,
        ),
      ),
    ),
  );
}

class ReadingTray extends StatelessWidget {
  const ReadingTray({
    required this.title,
    required this.closeLabel,
    required this.child,
    this.backLabel,
    this.back,
    super.key,
  });

  final String title, closeLabel;
  final String? backLabel;
  final VoidCallback? back;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final duration = motion(context, 255);
    final nested = back != null;
    return PopScope<void>(
      canPop: !nested,
      onPopInvokedWithResult: (popped, _) {
        if (!popped) back?.call();
      },
      child: AnimatedSize(
        alignment: Alignment.topCenter,
        duration: duration,
        curve: curve,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Container(
              width: 34,
              height: 4,
              margin: const EdgeInsets.only(top: 8),
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(2),
                color: Tones.of(context).ink.withValues(alpha: .28),
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(10, 3, 10, 8),
              child: Row(
                children: [
                  if (nested)
                    circle(backLabel!, Icons.chevron_left, back!)
                  else
                    circle(
                      closeLabel,
                      Icons.close,
                      () => Navigator.pop(context),
                    ),
                  const SizedBox(width: 10),
                  Expanded(
                    child: Semantics(
                      header: true,
                      child: text(title, 20, bold: true, tracking: -.45),
                    ),
                  ),
                  if (nested)
                    circle(
                      closeLabel,
                      Icons.check,
                      () => Navigator.pop(context),
                    ),
                ],
              ),
            ),
            Flexible(
              child: SingleChildScrollView(
                key: ValueKey(nested),
                padding: const EdgeInsets.fromLTRB(18, 0, 18, 18),
                child: TweenAnimationBuilder<double>(
                  duration: motion(context, 200),
                  curve: curve,
                  tween: Tween(begin: 0, end: 1),
                  builder: (_, value, body) =>
                      Opacity(opacity: value, child: body),
                  child: child,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
