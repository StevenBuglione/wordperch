import 'package:material_ui/material_ui.dart';

import '../../kit.dart';

class SheetPages extends StatelessWidget {
  const SheetPages({required this.deeper, required this.child, super.key});
  final bool deeper;
  final Widget child;

  @override
  Widget build(BuildContext context) => AnimatedSwitcher(
    duration: motion(context, 340),
    layoutBuilder: (current, earlier) => Stack(
      children: [
        for (final page in earlier)
          Positioned(
            top: 0,
            left: 0,
            right: 0,
            child: IgnorePointer(child: ExcludeSemantics(child: page)),
          ),
        ?current,
      ],
    ),
    transitionBuilder: (page, animation) {
      final inner = page.key == const ValueKey(true);
      return FadeTransition(
        opacity: animation.drive(
          CurveTween(curve: const Interval(.45, 1, curve: Curves.easeOut)),
        ),
        child: SlideTransition(
          textDirection: Directionality.of(context),
          position: animation.drive(
            Tween(
              begin: Offset(inner ? .24 : -.24, 0),
              end: Offset.zero,
            ).chain(CurveTween(curve: curve)),
          ),
          child: page,
        ),
      );
    },
    child: KeyedSubtree(key: ValueKey(deeper), child: child),
  );
}
