import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';

import '../kit.dart';
import '../ui/scroll_edge.dart';

class BookScrollEdge extends StatelessWidget {
  const BookScrollEdge(
    this.scroll,
    this.title, {
    required this.inset,
    required this.titleKey,
    required this.leading,
    required this.trailing,
    required this.shield,
    super.key,
  });

  const BookScrollEdge.behindToolbar(
    this.scroll, {
    required this.inset,
    super.key,
  }) : title = null,
       titleKey = null,
       leading = null,
       trailing = null,
       shield = false;

  static const double extent = kToolbarHeight + 46;

  final ScrollController scroll;
  final String? title;
  final GlobalKey? titleKey;
  final Widget? leading, trailing;
  final bool shield;
  final double inset;

  double _compact() {
    final box = titleKey?.currentContext?.findRenderObject();
    if (box is! RenderBox || !box.attached || !box.hasSize) return 0;
    final viewport = RenderAbstractViewport.of(box);
    final bottom = box.localToGlobal(
      Offset(0, box.size.height),
      ancestor: viewport,
    );
    return ((kToolbarHeight - bottom.dy) / 32).clamp(0.0, 1.0);
  }

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: scroll,
    child: title == null
        ? null
        : text(
            title!,
            17,
            bold: true,
            tracking: -.3,
            lines: 1,
            align: TextAlign.center,
          ),
    builder: (context, child) {
      final offset = scroll.hasClients ? scroll.offset : 0.0;
      final compact = child == null || offset <= 0 ? 0.0 : _compact();
      return Stack(
        fit: StackFit.expand,
        children: [
          ScrollEdge(
            top: true,
            strength: (offset / 68).clamp(0.0, 1.0),
            shade: .12 + compact * .62,
            topPlateau: child == null
                ? .55
                : (inset + kToolbarHeight) / (inset + extent),
          ),
          if (child != null)
            Positioned(
              top: inset,
              left: 0,
              right: 0,
              height: kToolbarHeight,
              child: Stack(
                fit: StackFit.expand,
                children: [
                  if (shield) const AbsorbPointer(),
                  Padding(
                    padding: const EdgeInsets.symmetric(horizontal: 16),
                    child: NavigationToolbar(
                      leading: Center(widthFactor: 1, child: leading),
                      trailing: trailing,
                      middle: IgnorePointer(
                        child: ExcludeSemantics(
                          child: Opacity(opacity: compact, child: child),
                        ),
                      ),
                    ),
                  ),
                ],
              ),
            ),
        ],
      );
    },
  );
}
