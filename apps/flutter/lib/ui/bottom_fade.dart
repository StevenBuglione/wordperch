import 'package:material_ui/material_ui.dart';

import 'access_scope.dart';

class BottomFade extends StatelessWidget {
  const BottomFade(this.enabled, this.child, {super.key});
  final bool enabled;
  final Widget child;

  @override
  Widget build(BuildContext context) => !enabled || AccessScope.opaque(context)
      ? child
      : ShaderMask(
          blendMode: BlendMode.dstIn,
          shaderCallback: (bounds) => LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: const [Colors.black, Colors.black, Colors.transparent],
            stops: [0, (1 - 28 / bounds.height).clamp(0.0, 1.0), 1],
          ).createShader(bounds),
          child: child,
        );
}
