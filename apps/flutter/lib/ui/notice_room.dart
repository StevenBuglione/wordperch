import 'package:flutter/widgets.dart';

import 'motion.dart';

class NoticeRoom extends StatelessWidget {
  const NoticeRoom(this.taken, {required this.child, super.key});
  final ValueNotifier<double> taken;
  final Widget child;
  static const _soft = 26.0;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: taken,
    child: child,
    builder: (context, taken, child) => TweenAnimationBuilder(
      tween: Tween(end: _overlap(context, taken)),
      duration: motion(context, 220),
      curve: curve,
      child: child,
      builder: (_, room, child) => Padding(
        padding: EdgeInsets.only(bottom: room),
        child: ShaderMask(
          blendMode: BlendMode.dstIn,
          shaderCallback: (box) => LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [
              const Color(0xffffffff),
              Color.fromRGBO(255, 255, 255, 1 - (room / _soft).clamp(0, 1)),
            ],
            stops: [1 - (_soft / box.height).clamp(0, 1), 1],
          ).createShader(box),
          child: child,
        ),
      ),
    ),
  );

  double _overlap(BuildContext context, double taken) {
    if (taken == 0) return 0;
    final box = context.findRenderObject();
    if (box is! RenderBox || !box.hasSize) return 0;
    final screen = MediaQuery.sizeOf(context).height;
    final below = screen - box.localToGlobal(Offset(0, box.size.height)).dy;
    return (taken + 8 - below).clamp(0, box.size.height * .6);
  }
}
