import 'dart:math' as math;
import 'package:flutter/material.dart';

import 'access_scope.dart';
import 'glass_surface.dart';
import 'motion.dart';
import 'press.dart';
import 'tones.dart';
import 'typography.dart';
import 'wp_glyph.dart';

class GlassMenuItem<T> {
  const GlassMenuItem(this.value, this.label, this.icon, {this.checked});
  final T value;
  final String label;
  final IconData icon;
  final bool? checked;
}

Future<T?> showGlassMenu<T>(
  BuildContext context, {
  required String dismiss,
  required List<GlassMenuItem<T>?> items,
}) {
  final anchor = context.findRenderObject()! as RenderBox;
  final navigator = Navigator.of(context);
  final overlay = navigator.overlay!.context.findRenderObject()! as RenderBox;
  final point = anchor.localToGlobal(Offset.zero, ancestor: overlay);
  final end = Directionality.of(context) == TextDirection.ltr
      ? overlay.size.width - point.dx - anchor.size.width
      : point.dx;
  final top = point.dy;
  return showGeneralDialog<T>(
    context: context,
    useRootNavigator: false,
    barrierLabel: dismiss,
    barrierDismissible: true,
    barrierColor: AccessScope.opaque(context) ? Colors.black54 : Colors.black26,
    transitionDuration: motion(context, 340),
    pageBuilder: (context, animation, _) =>
        _MenuPanel(items, top, end, animation),
    transitionBuilder: (_, _, _, child) => child,
  );
}

class _MenuPanel<T> extends StatelessWidget {
  const _MenuPanel(this.items, this.top, this.end, this.animation);
  final Animation<double> animation;
  final List<GlassMenuItem<T>?> items;
  final double top, end;
  @override
  Widget build(BuildContext context) {
    final padding = MediaQuery.paddingOf(context);
    final keyboard = MediaQuery.viewInsetsOf(context).bottom;
    final rtl = Directionality.of(context) == TextDirection.rtl;
    final bottom = math.max(12.0, math.max(keyboard, padding.bottom));
    final side = math.max(14.0, rtl ? padding.left : padding.right);
    return LayoutBuilder(
      builder: (context, box) {
        final first = math.max(8.0, padding.top);
        final y = top
            .clamp(first, math.max(first, box.maxHeight - bottom - 320))
            .toDouble();
        final inset = end
            .clamp(side, math.max(side, box.maxWidth - 300))
            .toDouble();
        return Padding(
          padding: EdgeInsetsDirectional.fromSTEB(
            math.max(14.0, rtl ? padding.right : padding.left),
            y,
            inset,
            bottom,
          ),
          child: Align(
            alignment: AlignmentDirectional.topEnd,
            child: Material(
              type: MaterialType.transparency,
              child: GlassMenuReveal(
                animation,
                child: SizedBox(
                  width: 286,
                  child: SingleChildScrollView(
                    padding: const EdgeInsets.all(8),
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        for (final item in items)
                          if (item == null)
                            Divider(
                              indent: 8,
                              endIndent: 8,
                              height: 13,
                              color: Tones.of(
                                context,
                              ).ink.withValues(alpha: .16),
                            )
                          else
                            Semantics(
                              checked: item.checked,
                              child: Press(
                                item.label,
                                () => Navigator.pop(context, item.value),
                                Container(
                                  constraints: const BoxConstraints(
                                    minHeight: 48,
                                  ),
                                  padding: const EdgeInsets.symmetric(
                                    horizontal: 12,
                                    vertical: 8,
                                  ),
                                  child: Row(
                                    spacing: 12,
                                    children: [
                                      WpGlyph(item.icon, size: 20),
                                      Expanded(
                                        child: text(
                                          item.label,
                                          17,
                                          tracking: -.25,
                                        ),
                                      ),
                                      if (item.checked == true)
                                        const WpGlyph(Icons.check, size: 19),
                                    ],
                                  ),
                                ),
                                radius: 15,
                              ),
                            ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}

class GlassMenuReveal extends StatefulWidget {
  const GlassMenuReveal(
    this.animation, {
    required this.child,
    this.originY = 0,
    super.key,
  });
  final Animation<double> animation;
  final Widget child;
  final double originY;

  @override
  State<GlassMenuReveal> createState() => _RevealState();
}

class _RevealState extends State<GlassMenuReveal> {
  CurvedAnimation timing() => CurvedAnimation(
    parent: widget.animation,
    curve: Curves.linear,
    reverseCurve: Curves.easeInCubic,
  );

  late CurvedAnimation animation = timing();
  double pull = 0;
  @override
  void didUpdateWidget(GlassMenuReveal oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.animation != widget.animation) {
      animation.dispose();
      animation = timing();
    }
  }

  @override
  void dispose() {
    animation.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final anchor = AlignmentDirectional.topEnd.resolve(
      Directionality.of(context),
    );
    return AnimatedBuilder(
      animation: animation,
      child: GestureDetector(
        excludeFromSemantics: true,
        onVerticalDragStart: (_) => pull = 0,
        onVerticalDragUpdate: (event) => pull += event.delta.dy,
        onVerticalDragEnd: (event) {
          if ((pull > 48 || (event.primaryVelocity ?? 0) > 780) &&
              widget.animation.isCompleted) {
            Navigator.of(context).pop();
          }
        },
        child: FadeTransition(
          opacity: animation.drive(
            CurveTween(curve: const Interval(.22, .8, curve: Curves.easeOut)),
          ),
          child: widget.child,
        ),
      ),
      builder: (_, body) {
        final p = curve.transform(animation.value);
        final x = .15 + .85 * p;
        final y = .08 + .92 * p;
        return Transform.translate(
          offset: Offset(0, widget.originY * (1 - p)),
          child: GlassSurface(
            radius: 26 + 100 * (1 - p) * (1 - p),
            child: Align(
              alignment: anchor,
              widthFactor: x,
              heightFactor: y,
              child: Transform.scale(
                alignment: anchor,
                scaleX: x,
                scaleY: y,
                child: body,
              ),
            ),
          ),
        );
      },
    );
  }
}
