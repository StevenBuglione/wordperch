import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../presets.dart';
import '../ui/couch/glow.dart';
import '../ui/couch/keeper.dart';
import '../ui/couch/press.dart';
import '../ui/couch/resume_key.dart';
import '../ui/couch/theme.dart';
import 'components.dart';

class Television extends StatelessWidget {
  const Television({required this.child, super.key});
  final Widget child;

  static KeyEventResult _once(FocusNode _, KeyEvent event) =>
      event is KeyRepeatEvent && OkKey.keys.contains(event.logicalKey)
      ? KeyEventResult.handled
      : ResumeKey.handle(event);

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
              textScaler: CanvasScaler(data.textScaler, scale),
              devicePixelRatio: data.devicePixelRatio / scale,
              padding: inset(data.padding),
              viewPadding: inset(data.viewPadding),
              viewInsets: data.viewInsets * scale,
              systemGestureInsets: data.systemGestureInsets * scale,
            ),
            child: _remote(
              kIsWeb
                  ? Shortcuts(
                      shortcuts: const {
                        SingleActivator(LogicalKeyboardKey.arrowLeft):
                            DirectionalFocusIntent(TraversalDirection.left),
                        SingleActivator(LogicalKeyboardKey.arrowRight):
                            DirectionalFocusIntent(TraversalDirection.right),
                        SingleActivator(LogicalKeyboardKey.arrowUp):
                            DirectionalFocusIntent(TraversalDirection.up),
                        SingleActivator(LogicalKeyboardKey.arrowDown):
                            DirectionalFocusIntent(TraversalDirection.down),
                      },
                      child: child,
                    )
                  : child,
            ),
          ),
        ),
      ),
    );
  }

  Widget _remote(Widget child) => FocusKeeper(
    child: Focus(
      canRequestFocus: false,
      skipTraversal: true,
      onKeyEvent: _once,
      child: Builder(
        builder: (context) => Theme(
          data: couchTheme(Theme.of(context)),
          child: CouchStage(child: child),
        ),
      ),
    ),
  );
}

class CanvasScaler extends TextScaler {
  const CanvasScaler(this.chosen, this.canvas);
  final TextScaler chosen;
  final double canvas;

  @override
  double scale(double size) => chosen.scale(size / canvas) * canvas;

  @override
  double get textScaleFactor => scale(14) / 14;

  @override
  bool operator ==(Object other) =>
      other is CanvasScaler && other.chosen == chosen && other.canvas == canvas;

  @override
  int get hashCode => Object.hash(chosen, canvas);
}
