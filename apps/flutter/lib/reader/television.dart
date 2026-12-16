import 'package:flutter/material.dart';
import 'components.dart';

/// Android TV maps a 1080p surface to as few as 960 logical pixels.
/// Keep the TV design grid independent of the system's density selector.
/// Keyboard and safe-area insets still describe the corresponding pixels.
class Television extends StatelessWidget {
  const Television({required this.child, super.key});
  final Widget child;
  @override
  Widget build(BuildContext context) {
    final data = MediaQuery.of(context);
    if (data.size.isEmpty) return const SizedBox.shrink();
    final scale = 1920 / data.size.width;
    final size = data.size * scale;
    return DisplayScope(
      true,
      child: FittedBox(
        child: SizedBox.fromSize(
          size: size,
          child: MediaQuery(
            data: data.copyWith(
              size: size,
              devicePixelRatio: data.devicePixelRatio / scale,
              padding: data.padding * scale,
              viewPadding: data.viewPadding * scale,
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
