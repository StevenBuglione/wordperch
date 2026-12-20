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
  const GlassMenuItem(this.value, this.label, this.icon, {this.checked})
    : submenu = null;
  const GlassMenuItem.submenu(this.label, this.icon, this.submenu)
    : value = null,
      checked = null;
  final T? value;
  final List<GlassMenuItem<T>?>? submenu;
  final String label;
  final IconData? icon;
  final bool? checked;
}

Future<T?> showGlassMenu<T>(
  BuildContext context, {
  required String dismiss,
  required List<GlassMenuItem<T>?> items,
  AlignmentDirectional origin = AlignmentDirectional.topEnd,
  double width = 286,
  String? heading,
}) {
  return showGlassPopover<T>(
    context,
    dismiss: dismiss,
    origin: origin,
    width: width,
    builder: (_) => _MenuChoices(items, origin, heading),
  );
}

class _MenuChoices<T> extends StatefulWidget {
  const _MenuChoices(this.items, this.origin, this.heading);
  final List<GlassMenuItem<T>?> items;
  final AlignmentDirectional origin;
  final String? heading;
  @override
  State<_MenuChoices<T>> createState() => _ChoicesState<T>();
}

class _ChoicesState<T> extends State<_MenuChoices<T>> {
  final parents = <GlassMenuItem<T>>[];
  @override
  Widget build(BuildContext context) {
    final current = parents.lastOrNull;
    final items = current?.submenu ?? widget.items;
    final content = Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (current != null)
          Press(
            MaterialLocalizations.of(context).backButtonTooltip,
            () => setState(parents.removeLast),
            ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 48),
              child: Row(
                spacing: 10,
                children: [
                  const WpGlyph(Icons.chevron_left, size: 21),
                  Expanded(child: text(current.label, 17, bold: true)),
                ],
              ),
            ),
          )
        else if (widget.heading case final title?)
          Padding(
            padding: const EdgeInsets.fromLTRB(12, 8, 12, 4),
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: text(title, 14, weight: FontWeight.w600, color: muted),
            ),
          ),
        for (final item in items)
          if (item == null)
            Divider(
              indent: 8,
              endIndent: 8,
              height: 13,
              color: Tones.of(context).ink.withValues(alpha: .16),
            )
          else
            Semantics(
              checked: item.checked,
              child: Press(
                item.label,
                () {
                  if (item.submenu != null) {
                    setState(() => parents.add(item));
                  } else {
                    Navigator.pop(context, item.value);
                  }
                },
                Container(
                  constraints: const BoxConstraints(minHeight: 48),
                  padding: const EdgeInsets.symmetric(
                    horizontal: 12,
                    vertical: 8,
                  ),
                  child: Row(
                    spacing: 12,
                    children: [
                      if (item.icon case final icon?)
                        WpGlyph(icon, size: 20)
                      else if (item.checked != null)
                        SizedBox.square(
                          dimension: 19,
                          child: item.checked!
                              ? const WpGlyph(Icons.check, size: 19)
                              : null,
                        ),
                      Expanded(child: text(item.label, 17, tracking: -.25)),
                      if (item.submenu != null)
                        WpGlyph(
                          Icons.chevron_right,
                          size: 17,
                          color: Tones.of(context).secondary,
                        ),
                      if (item.icon != null && item.checked == true)
                        const WpGlyph(Icons.check, size: 19),
                    ],
                  ),
                ),
                radius: 15,
              ),
            ),
      ],
    );
    if (!widget.items.any((item) => item?.submenu != null)) return content;
    return AnimatedSize(
      duration: motion(context, 240),
      alignment: widget.origin,
      curve: curve,
      child: TweenAnimationBuilder<double>(
        key: ValueKey(current),
        tween: Tween(begin: current == null ? 1 : 0, end: 1),
        duration: motion(context, 180),
        builder: (_, value, child) => Opacity(opacity: value, child: child),
        child: content,
      ),
    );
  }
}

Future<T?> showGlassPopover<T>(
  BuildContext context, {
  required String dismiss,
  required AlignmentDirectional origin,
  required double width,
  required WidgetBuilder builder,
}) {
  final anchor = context.findRenderObject()! as RenderBox;
  final navigator = Navigator.of(context);
  final overlay = navigator.overlay!.context.findRenderObject()! as RenderBox;
  final point = anchor.localToGlobal(Offset.zero, ancestor: overlay);
  final trigger = point & anchor.size;
  return showGeneralDialog<T>(
    context: context,
    useRootNavigator: false,
    barrierLabel: dismiss,
    barrierDismissible: true,
    barrierColor: AccessScope.opaque(context)
        ? Colors.black54
        : origin.y > 0
        ? Colors.black12
        : Colors.black26,
    transitionDuration: motion(context, 340),
    pageBuilder: (context, animation, _) =>
        _MenuPanel(trigger, origin, width, animation, builder),
    transitionBuilder: (_, _, _, child) => child,
  );
}

class _MenuPanel extends StatelessWidget {
  const _MenuPanel(
    this.trigger,
    this.origin,
    this.width,
    this.animation,
    this.builder,
  );
  final Animation<double> animation;
  final WidgetBuilder builder;
  final Rect trigger;
  final AlignmentDirectional origin;
  final double width;
  @override
  Widget build(BuildContext context) {
    final padding = MediaQuery.paddingOf(context);
    final keyboard = MediaQuery.viewInsetsOf(context).bottom;
    final alignment = origin.resolve(Directionality.of(context));
    final above = alignment.y > 0;
    final top = math.max(8.0, padding.top);
    final bottom = math.max(12.0, math.max(keyboard, padding.bottom));
    final left = math.max(14.0, padding.left);
    final right = math.max(14.0, padding.right);
    return LayoutBuilder(
      builder: (context, box) {
        final free = math.max(0.0, box.maxHeight - top - bottom - 320);
        final y = above
            ? (box.maxHeight - trigger.top + 8 - bottom)
            : (trigger.top - top);
        final offset = y.clamp(0.0, free).toDouble();
        final start =
            trigger.left + (trigger.width - width) * (alignment.x + 1) / 2;
        final x = start
            .clamp(left, math.max(left, box.maxWidth - width - right))
            .toDouble();
        return Padding(
          padding: EdgeInsets.fromLTRB(
            x,
            top + (above ? 0 : offset),
            math.max(right, box.maxWidth - x - width),
            bottom + (above ? offset : 0),
          ),
          child: Align(
            alignment: alignment,
            child: Material(
              type: MaterialType.transparency,
              child: GlassMenuReveal(
                animation,
                origin: origin,
                originY: above ? trigger.height / 2 + 8 : 0,
                child: SizedBox(
                  width: width,
                  child: SingleChildScrollView(
                    padding: const EdgeInsets.all(8),
                    child: Builder(builder: builder),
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
    this.origin = AlignmentDirectional.topEnd,
    super.key,
  });
  final Animation<double> animation;
  final Widget child;
  final double originY;
  final AlignmentDirectional origin;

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
    final anchor = widget.origin.resolve(Directionality.of(context));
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
