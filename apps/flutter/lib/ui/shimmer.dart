import 'dart:async';

import 'package:flutter/widgets.dart';

class Shimmer extends StatefulWidget {
  const Shimmer(this.child, {super.key});
  final Widget child;

  @override
  State<Shimmer> createState() => _ShimmerState();
}

class _ShimmerState extends State<Shimmer> with SingleTickerProviderStateMixin {
  late final sweep = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1900),
  );

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (MediaQuery.disableAnimationsOf(context)) {
      sweep.stop();
    } else if (!sweep.isAnimating) {
      unawaited(sweep.repeat());
    }
  }

  @override
  void dispose() {
    sweep.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    if (MediaQuery.disableAnimationsOf(context)) return widget.child;
    const bright = Color(0xff000000), low = Color(0x7a000000);
    return RepaintBoundary(
      child: AnimatedBuilder(
        animation: sweep,
        child: widget.child,
        builder: (context, child) {
          final at = -1.6 + sweep.value * 3.6;
          return ShaderMask(
            blendMode: BlendMode.dstIn,
            shaderCallback: LinearGradient(
              begin: Alignment(at - .7, 0),
              end: Alignment(at + .7, 0),
              colors: const [low, bright, low],
            ).createShader,
            child: child,
          );
        },
      ),
    );
  }
}
