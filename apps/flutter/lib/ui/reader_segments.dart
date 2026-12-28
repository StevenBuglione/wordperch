import 'dart:ui' show SemanticsRole;

import 'package:material_ui/material_ui.dart';

import 'adaptive.dart';
import 'motion.dart';
import 'press.dart';
import 'tones.dart';
import 'typography.dart';

class ReaderSegments<T> extends StatefulWidget {
  const ReaderSegments({
    required this.values,
    required this.selected,
    required this.choose,
    this.prominent = false,
    this.tabs = false,
    this.flat = false,
    this.rail,
    this.thumb,
    super.key,
  });
  final Map<T, String> values;
  final T selected;
  final bool prominent, tabs, flat;
  final Color? rail, thumb;
  final ValueChanged<T> choose;

  @override
  State<ReaderSegments<T>> createState() => _ReaderSegmentsState<T>();
}

class _ReaderSegmentsState<T> extends State<ReaderSegments<T>> {
  double? position;
  void cancel() {
    if (position != null) setState(() => position = null);
  }

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final d = displayOf(context);
    final target = widget.prominent
        ? 58.0
        : d.tabletTools
        ? 48.0
        : 44.0;
    final phone = d.mobile && !d.short;
    final inset =
        phone &&
            !widget.prominent &&
            MediaQuery.textScalerOf(context).scale(14) <= 18
        ? 6.0
        : 0.0;
    final items = widget.values.keys.toList();
    final index = items.indexOf(widget.selected);
    final selected = position ?? index.toDouble();
    final contrast =
        tones == Tones.contrast || MediaQuery.highContrastOf(context);
    final ink = contrast ? tones.canvas : tones.ink;
    final rtl = Directionality.of(context) == TextDirection.rtl;
    final darkRail = phone && tones == Tones.phoneDark && !contrast;
    return _Rail(
      color:
          widget.rail ??
          (darkRail
              ? const Color(0xff39393c)
              : tones.canvas.withValues(alpha: .46)),
      inset: inset,
      child: Padding(
        padding: EdgeInsets.symmetric(horizontal: 3, vertical: phone ? 0 : 3),
        child: LayoutBuilder(
          builder: (context, size) {
            final unit = size.maxWidth / items.length;
            void move(double x) {
              final location = rtl ? size.maxWidth - x : x;
              setState(() {
                position = (location / unit - .5)
                    .clamp(0, items.length - 1)
                    .toDouble();
              });
            }

            void select(int n) {
              if (index != n) widget.choose(items[n]);
            }

            return Listener(
              onPointerCancel: (_) => cancel(),
              child: GestureDetector(
                excludeFromSemantics: true,
                onHorizontalDragStart: (e) => move(e.localPosition.dx),
                onHorizontalDragUpdate: (e) => move(e.localPosition.dx),
                onHorizontalDragCancel: cancel,
                onHorizontalDragEnd: (_) {
                  final n = position?.round();
                  cancel();
                  if (n != null) select(n);
                },
                child: Stack(
                  children: [
                    AnimatedPositionedDirectional(
                      duration: position != null
                          ? Duration.zero
                          : motion(context, 235),
                      curve: curve,
                      start: selected * unit,
                      top: phone ? inset + 2 : 0,
                      bottom: phone ? inset + 2 : 0,
                      width: unit,
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          color: contrast
                              ? tones.ink
                              : darkRail
                              ? const Color(0xff636367)
                              : widget.thumb ??
                                    Color.alphaBlend(
                                      tones.control,
                                      tones.raised,
                                    ),
                          borderRadius: BorderRadius.circular(60),
                          border: Border.all(
                            color: tones.ink.withValues(alpha: .09),
                            width: .8,
                          ),
                          boxShadow: [
                            if (!widget.flat)
                              const BoxShadow(
                                blurRadius: 5,
                                color: Color(0x20000000),
                              ),
                          ],
                        ),
                      ),
                    ),
                    IntrinsicHeight(
                      child: Semantics(
                        role: widget.tabs ? SemanticsRole.tabBar : null,
                        container: widget.tabs,
                        explicitChildNodes: widget.tabs,
                        child: Row(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            for (final (n, key) in items.indexed)
                              Expanded(
                                child: Semantics(
                                  role: widget.tabs ? SemanticsRole.tab : null,
                                  selected: n == index,
                                  inMutuallyExclusiveGroup: true,
                                  child: Press(
                                    widget.values[key]!,
                                    () => select(n),
                                    Container(
                                      constraints: BoxConstraints(
                                        minHeight: target,
                                      ),
                                      padding: const EdgeInsets.symmetric(
                                        horizontal: 5,
                                        vertical: 7,
                                      ),
                                      alignment: Alignment.center,
                                      child: _Fitted(
                                        phone: phone,
                                        child: text(
                                          widget.values[key]!,
                                          widget.prominent
                                              ? 17
                                              : phone
                                              ? 13
                                              : 15,
                                          weight: phone && n != selected.round()
                                              ? FontWeight.w500
                                              : FontWeight.w600,
                                          color: n == selected.round()
                                              ? ink
                                              : darkRail
                                              ? tones.ink
                                              : tones.secondary,
                                          align: TextAlign.center,
                                        ),
                                      ),
                                    ),
                                    grow: false,
                                  ),
                                ),
                              ),
                          ],
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            );
          },
        ),
      ),
    );
  }
}

class _Fitted extends StatelessWidget {
  const _Fitted({required this.phone, required this.child});
  final bool phone;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final fitted = FittedBox(fit: BoxFit.scaleDown, child: child);
    return phone
        ? MediaQuery.withClampedTextScaling(maxScaleFactor: 1.6, child: fitted)
        : fitted;
  }
}

class _Rail extends StatelessWidget {
  const _Rail({required this.color, required this.inset, required this.child});
  final Color color;
  final double inset;
  final Widget child;
  @override
  Widget build(BuildContext context) => Stack(
    children: [
      Positioned.fill(
        top: inset,
        bottom: inset,
        child: DecoratedBox(
          decoration: BoxDecoration(
            color: color,
            borderRadius: BorderRadius.circular(60),
          ),
        ),
      ),
      child,
    ],
  );
}
