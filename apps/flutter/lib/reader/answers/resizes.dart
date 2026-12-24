import 'package:material_ui/material_ui.dart';

import '../../kit.dart';

class Resizes extends StatelessWidget {
  const Resizes(
    this.child, {
    required this.curve,
    this.milliseconds = 300,
    this.clip = Clip.hardEdge,
    super.key,
  });
  final Widget child;
  final Curve curve;
  final int milliseconds;
  final Clip clip;

  @override
  Widget build(BuildContext context) => MediaQuery.disableAnimationsOf(context)
      ? child
      : AnimatedSize(
          duration: motion(context, milliseconds),
          curve: curve,
          alignment: Alignment.topLeft,
          clipBehavior: clip,
          child: child,
        );
}
