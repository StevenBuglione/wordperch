import 'dart:math' as math;

import 'package:flutter/material.dart';

import '../presets.dart';
import 'components.dart';

class Television extends StatelessWidget {
  const Television({required this.child, super.key});
  final Widget child;
  @override
  Widget build(BuildContext context) {
    final data = MediaQuery.of(context);
    if (data.size.isEmpty) return const SizedBox.shrink();
    const canvas = Display.tv;
    final scale = canvas.w / data.size.width;
    final size = data.size * scale;
    EdgeInsets inset(EdgeInsets value) => EdgeInsets.fromLTRB(
      math.max(canvas.side, value.left * scale),
      math.max(canvas.top, value.top * scale),
      math.max(canvas.side, value.right * scale),
      math.max(canvas.bottom, value.bottom * scale),
    );
    return DisplayScope(
      true,
      child: FittedBox(
        child: SizedBox.fromSize(
          size: size,
          child: MediaQuery(
            data: data.copyWith(
              size: size,
              devicePixelRatio: data.devicePixelRatio / scale,
              padding: inset(data.padding),
              viewPadding: inset(data.viewPadding),
              viewInsets: data.viewInsets * scale,
              systemGestureInsets: data.systemGestureInsets * scale,
            ),
            child: child,
          ),
        ),
      ),
    );
  }
}
