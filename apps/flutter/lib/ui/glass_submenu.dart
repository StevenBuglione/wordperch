import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import 'motion.dart';

class GlassSubmenu extends StatefulWidget {
  const GlassSubmenu({required this.menu, required this.shortcuts, super.key});

  final Widget Function(VoidCallback open) menu;
  final Widget Function(VoidCallback back) shortcuts;

  @override
  State<GlassSubmenu> createState() => _GlassSubmenuState();
}

class _GlassSubmenuState extends State<GlassSubmenu>
    with SingleTickerProviderStateMixin {
  late final position = AnimationController(vsync: this, value: 0);
  bool nested = false;
  double drag = 0;

  @override
  void dispose() {
    position.dispose();
    super.dispose();
  }

  void settle(bool open) {
    if (open != nested) setState(() => nested = open);
    final target = open ? 1.0 : 0.0;
    final ms = (270 * (target - position.value).abs()).round();
    position.animateTo(target, duration: motion(context, ms), curve: curve);
  }

  @override
  Widget build(BuildContext context) {
    final direction = Directionality.of(context) == TextDirection.rtl ? -1 : 1;
    final reduced = MediaQuery.disableAnimationsOf(context);
    final menu = widget.menu(() => settle(true));
    final shortcuts = widget.shortcuts(() => settle(false));
    return PopScope(
      canPop: !nested,
      onPopInvokedWithResult: (popped, _) {
        if (!popped && mounted) settle(false);
      },
      child: LayoutBuilder(
        builder: (context, box) => GestureDetector(
          behavior: HitTestBehavior.opaque,
          onHorizontalDragStart: (_) {
            position.stop();
            drag = position.value;
          },
          onHorizontalDragUpdate: (details) {
            drag = (drag - direction * details.delta.dx / box.maxWidth).clamp(
              0.0,
              1.0,
            );
            if (!reduced) position.value = drag;
          },
          onHorizontalDragEnd: (details) {
            final velocity = direction * details.velocity.pixelsPerSecond.dx;
            settle(velocity.abs() > 450 ? velocity < 0 : drag > .5);
          },
          onHorizontalDragCancel: () => settle(nested),
          child: AnimatedBuilder(
            animation: position,
            builder: (context, _) {
              final progress = reduced ? (nested ? 1.0 : 0.0) : position.value;
              Widget layer(bool quick) {
                final active = quick == nested;
                return FractionalTranslation(
                  key: ValueKey(quick),
                  translation: Offset(
                    direction * ((quick ? 1 : 0) - progress),
                    0,
                  ),
                  child: ExcludeFocus(
                    excluding: !active,
                    child: ExcludeSemantics(
                      excluding: !active,
                      child: IgnorePointer(
                        ignoring: !active,
                        child: SingleChildScrollView(
                          primary: false,
                          child: quick ? shortcuts : menu,
                        ),
                      ),
                    ),
                  ),
                );
              }

              return _Panels(
                progress,
                children: [
                  if (progress < 1) layer(false),
                  if (progress > 0) layer(true),
                ],
              );
            },
          ),
        ),
      ),
    );
  }
}

class _Panels extends MultiChildRenderObjectWidget {
  const _Panels(this.progress, {required super.children});
  final double progress;

  @override
  _PanelStack createRenderObject(BuildContext context) => _PanelStack(progress);
  @override
  void updateRenderObject(BuildContext context, _PanelStack renderObject) {
    renderObject.progress = progress;
  }
}

class _PanelStack extends RenderStack {
  _PanelStack(this._progress) : super(alignment: Alignment.topLeft);

  double _progress;
  set progress(double value) {
    if (value == _progress) return;
    _progress = value;
    markNeedsLayout();
  }

  @override
  Size computeDryLayout(BoxConstraints constraints) {
    if (childCount != 2) return super.computeDryLayout(constraints);
    final loose = constraints.loosen();
    return constraints.constrain(
      Size.lerp(
        firstChild!.getDryLayout(loose),
        lastChild!.getDryLayout(loose),
        _progress,
      )!,
    );
  }

  @override
  void performLayout() {
    super.performLayout();
    if (childCount == 2) {
      size = constraints.constrain(
        Size.lerp(firstChild!.size, lastChild!.size, _progress)!,
      );
    }
  }
}
