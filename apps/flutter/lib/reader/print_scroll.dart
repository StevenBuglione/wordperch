import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart' show ScrollCacheExtent;

import '../domain/print_layout.dart';

class PrintScroll extends StatefulWidget {
  const PrintScroll({
    super.key,
    required this.layout,
    required this.page,
    required this.depth,
    required this.jump,
    required this.onScroll,
    required this.builder,
    required this.fit,
    required this.toggleFit,
    required this.zoom,
    required this.onZoom,
    required this.toggleBars,
    this.inset = EdgeInsets.zero,
    this.cache,
    this.end,
  });
  final PrintLayout layout;
  final EdgeInsets inset;
  final ScrollCacheExtent? cache;
  final int page, jump;
  final double depth, zoom;
  final bool fit;
  final void Function(int, double) onScroll;
  final ValueChanged<double> onZoom;
  final VoidCallback toggleFit, toggleBars;
  final IndexedWidgetBuilder builder;
  final Widget? end;
  @override
  State<PrintScroll> createState() => _PrintScroll();
}

class _PrintScroll extends State<PrintScroll> {
  final down = ScrollController(keepScrollOffset: false),
      across = ScrollController(keepScrollOffset: false);
  final pointers = <int, Offset>{};
  double? pinch;
  Size? bounds;
  EdgeInsets? previousInset;
  double? previousZoom;
  bool? previousFit;
  int? lastJump;
  List<double> tops = [];
  bool adjusting = false;

  @override
  void initState() {
    super.initState();
    down.addListener(track);
  }

  @override
  void dispose() {
    down.dispose();
    across.dispose();
    super.dispose();
  }

  void track() {
    if (adjusting || !down.hasClients || tops.isEmpty) return;
    final pixels = down.offset;
    int a = 0, b = tops.length - 1;
    while (b - a > 1) {
      final mid = (a + b) ~/ 2;
      if (tops[mid] <= pixels + .5) {
        a = mid;
      } else {
        b = mid;
      }
    }
    final depth = ((pixels - tops[a]) / (tops[a + 1] - tops[a] - 10)).clamp(
      0.0,
      1.0,
    );
    widget.onScroll(a, depth);
  }

  void measure(Size size) {
    if (bounds == size &&
        previousInset == widget.inset &&
        lastJump == widget.jump &&
        previousZoom == widget.zoom &&
        previousFit == widget.fit) {
      return;
    }
    final was = bounds;
    final center = was != null && across.hasClients
        ? (across.offset + was.width / 2) / (was.width * previousZoom!)
        : .5;
    tops = [0];
    for (final page in widget.layout.pages) {
      final w = widget.fit
          ? math.min(
              size.width,
              math.max(1.0, size.height - widget.inset.vertical) * page.ratio,
            )
          : size.width;
      tops.add(tops.last + w * widget.zoom / page.ratio + 10);
    }
    previousInset = widget.inset;
    bounds = size;
    previousFit = widget.fit;
    lastJump = widget.jump;
    previousZoom = widget.zoom;
    adjusting = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !down.hasClients || !across.hasClients) return;
      final i = widget.page;
      final y = tops[i] + (tops[i + 1] - tops[i] - 10) * widget.depth;
      down.jumpTo(y.clamp(0.0, down.position.maxScrollExtent));
      across.jumpTo(
        (size.width * (center * widget.zoom - .5)).clamp(
          0.0,
          across.position.maxScrollExtent,
        ),
      );
      adjusting = false;
    });
  }

  void pointer(PointerEvent event) {
    pointers[event.pointer] = event.localPosition;
    if (pointers.length != 2) return;
    final distance = (pointers.values.first - pointers.values.last).distance;
    if (pinch != null && pinch! > 0) {
      widget.onZoom((widget.zoom * distance / pinch!).clamp(1.0, 5.0));
    }
    pinch = distance;
  }

  void release(PointerEvent event) {
    pointers.remove(event.pointer);
    pinch = null;
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final size = box.biggest;
      measure(size);
      final count = widget.layout.pages.length;
      final extra = widget.end == null
          ? math.max(
              0.0,
              size.height -
                  widget.inset.vertical -
                  (tops.last - tops[count - 1]),
            )
          : size.height;
      return Listener(
        onPointerDown: pointer,
        onPointerMove: pointer,
        onPointerUp: release,
        onPointerCancel: release,
        child: GestureDetector(
          onDoubleTap: widget.toggleFit,
          onTap: widget.toggleBars,
          excludeFromSemantics: true,
          child: SingleChildScrollView(
            controller: across,
            scrollDirection: Axis.horizontal,
            physics: widget.zoom <= 1
                ? const NeverScrollableScrollPhysics()
                : null,
            child: SizedBox(
              width: size.width * widget.zoom,
              child: ListView.builder(
                padding: widget.inset,
                controller: down,
                scrollCacheExtent: widget.cache,
                itemCount: count + (extra > 0 ? 1 : 0),
                itemExtentBuilder: (i, _) =>
                    i == count ? extra : tops[i + 1] - tops[i],
                itemBuilder: (context, i) => i == count
                    ? widget.end ?? const SizedBox.shrink()
                    : Padding(
                        padding: const EdgeInsets.only(bottom: 10),
                        child: widget.builder(context, i),
                      ),
              ),
            ),
          ),
        ),
      );
    },
  );
}
