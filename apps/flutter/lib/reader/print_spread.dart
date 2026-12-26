import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

Alignment towardSpine(List<int> pages, int page, bool rtl) => pages.length < 2
    ? Alignment.center
    : (page == pages.first) != rtl
    ? Alignment.centerRight
    : Alignment.centerLeft;

class PrintSpread extends StatefulWidget {
  const PrintSpread({
    super.key,
    required this.pages,
    this.singlePageCount,
    required this.rtl,
    required this.turn,
    required this.toggleBars,
    required this.zoom,
    required this.onZoom,
    required this.builder,
  });
  final List<int> pages;
  final int? singlePageCount;
  final bool rtl;
  final ValueChanged<int> turn;
  final VoidCallback toggleBars;
  final double zoom;
  final ValueChanged<double> onZoom;
  final IndexedWidgetBuilder builder;
  @override
  State<PrintSpread> createState() => _PrintSpread();
}

class _PrintSpread extends State<PrintSpread> {
  final matrix = TransformationController();
  final focus = FocusNode();
  Size size = Size.zero;
  Offset? start;
  int pointers = 0;
  void zoom() {
    widget.onZoom(
      const [1.5, 2.0, 3.0].where((z) => z > widget.zoom + .01).firstOrNull ??
          1.0,
    );
  }

  @override
  void dispose() {
    matrix.dispose();
    focus.dispose();
    super.dispose();
  }

  @override
  void didUpdateWidget(PrintSpread old) {
    super.didUpdateWidget(old);
    if (old.pages.first != widget.pages.first ||
        old.pages.length != widget.pages.length ||
        old.rtl != widget.rtl) {
      matrix.value = Matrix4.identity();
    }
    final z = widget.zoom;
    if (z != matrix.value.getMaxScaleOnAxis()) {
      matrix.value = Matrix4.identity()
        ..translateByDouble(
          size.width * (1 - z) / 2,
          size.height * (1 - z) / 2,
          0,
          1,
        )
        ..scaleByDouble(z, z, 1, 1);
    }
  }

  void side(int sign) => widget.turn(widget.rtl ? -sign : sign);
  KeyEventResult key(FocusNode node, KeyEvent event) {
    if (event is KeyUpEvent) return KeyEventResult.ignored;
    final k = event.logicalKey;
    final dx = k == LogicalKeyboardKey.arrowRight
        ? 1
        : k == LogicalKeyboardKey.arrowLeft
        ? -1
        : 0;
    final dy = k == LogicalKeyboardKey.arrowDown
        ? 1
        : k == LogicalKeyboardKey.arrowUp
        ? -1
        : 0;
    if (dx != 0 || dy != 0) {
      if (widget.zoom > 1) {
        final m = matrix.value.clone();
        final t = m.getTranslation();
        double pan(double at, int direction, double extent) =>
            (at - direction * extent * .25).clamp(
              extent * (1 - widget.zoom),
              0.0,
            );
        m.setTranslationRaw(
          pan(t.x, dx, size.width),
          pan(t.y, dy, size.height),
          0,
        );
        matrix.value = m;
      } else if (dx != 0) {
        side(dx);
      } else {
        return KeyEventResult.ignored;
      }
    } else if (k == LogicalKeyboardKey.select ||
        k == LogicalKeyboardKey.enter ||
        k == LogicalKeyboardKey.space) {
      zoom();
    } else {
      return KeyEventResult.ignored;
    }
    return KeyEventResult.handled;
  }

  Widget pageView(BuildContext context) {
    final count = widget.singlePageCount;
    if (count == null) {
      return Row(
        textDirection: widget.rtl ? TextDirection.rtl : TextDirection.ltr,
        children: [
          for (final index in widget.pages)
            Expanded(
              key: ValueKey(index),
              child: widget.builder(context, index),
            ),
        ],
      );
    }
    final current = widget.pages.single;
    return Stack(
      fit: StackFit.expand,
      children: [
        for (final index in [
          current,
          if (widget.zoom == 1 && current + 1 < count) current + 1,
        ])
          Offstage(
            key: ValueKey(index),
            offstage: index != current,
            child: widget.builder(context, index),
          ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) => Focus(
    focusNode: focus,
    autofocus: true,
    onKeyEvent: key,
    child: LayoutBuilder(
      builder: (context, box) {
        size = box.biggest;
        return Listener(
          onPointerDown: (e) {
            pointers++;
            start = pointers == 1 && widget.zoom == 1 ? e.localPosition : null;
          },
          onPointerCancel: (_) {
            pointers--;
            start = null;
          },
          onPointerUp: (e) {
            pointers--;
            if (start == null) return;
            final delta = e.localPosition - start!;
            start = null;
            if (delta.dx.abs() > 48 && delta.dx.abs() > delta.dy.abs() * 1.5) {
              side(delta.dx < 0 ? 1 : -1);
            }
          },
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            excludeFromSemantics: true,
            onDoubleTap: zoom,
            onTapUp: (e) {
              focus.requestFocus();
              final fraction = e.localPosition.dx / box.maxWidth;
              if (widget.zoom != 1 ||
                  (fraction >= 1 / 3 && fraction <= 2 / 3)) {
                widget.toggleBars();
              } else {
                side(fraction < .5 ? -1 : 1);
              }
            },
            child: InteractiveViewer(
              transformationController: matrix,
              minScale: 1,
              maxScale: 5,
              panEnabled: widget.zoom > 1,
              onInteractionEnd: (_) =>
                  widget.onZoom(matrix.value.getMaxScaleOnAxis().clamp(1, 5)),
              child: pageView(context),
            ),
          ),
        );
      },
    ),
  );
}
