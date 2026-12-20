import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart' show ScrollDirection;

import '../domain/text_anchor.dart';
import 'page_layout.dart';

class _ChapterGeometry {
  _ChapterGeometry(this.layout);
  final PageLayout layout;
  final _parts = <_Part>[];
  final _lines = <({double top, int at})>[];
  bool get complete =>
      _parts.isNotEmpty && _parts.last.end == layout.source.length;
  double get bottom => _parts.lastOrNull?.bottom ?? 0;
  void _extend() {
    final start = _parts.lastOrNull?.end ?? 0;
    final page = layout.page(start);
    final art = layout.pictures(start, page.end);
    final cuts = {start, ...art.map((v) => v.at), page.end}.toList()..sort();
    final runs = <({int at, double top})>[];
    double height = 0;
    for (int i = 0; i < cuts.length - 1; i++) {
      final visual = layout.run(cuts[i], cuts[i + 1]);
      final painter = layout.measure(cuts[i], cuts[i + 1], visual);
      try {
        for (final line in painter.computeLineMetrics()) {
          final position = painter.getPositionForOffset(
            Offset(0, line.baseline),
          );
          final first = painter.getLineBoundary(position).start;
          runs.add((
            at: cuts[i] + visual.sourceIndex(first),
            top: height + line.baseline - line.ascent,
          ));
        }
        height += painter.height;
      } finally {
        painter.dispose();
      }
    }
    final figure = art.isEmpty
        ? 0.0
        : ((layout.size.height - height) / art.length).clamp(
            0.0,
            layout.figureHeight,
          );
    final base = bottom;
    for (final r in runs) {
      final top = base + r.top + art.where((v) => v.at <= r.at).length * figure;
      _lines.add((top: top, at: r.at));
    }
    _parts.add(
      _Part(start, page.end, base, math.max(1.0, height + figure * art.length)),
    );
  }

  _Part? _part(int index) {
    if (index < 0) return null;
    while (_parts.length <= index && !complete) {
      _extend();
    }
    return index < _parts.length ? _parts[index] : null;
  }

  int indexAt(int offset) {
    while (!complete && (_parts.isEmpty || _parts.last.end <= offset)) {
      _extend();
    }
    return _parts
        .lastIndexWhere((v) => v.start <= offset)
        .clamp(0, _parts.length - 1);
  }

  double position(int offset) {
    final block = _part(indexAt(offset))!;
    if (offset == block.start) return block.top;
    return _lines.where((r) => r.at <= offset).lastOrNull?.top ?? block.top;
  }

  double passagePosition(int offset) {
    final line = position(offset);
    final space = layout.size.height * .2;
    if (line <= space) return 0;
    final index = _floor((v) => v.top < line - space);
    return index < _lines.length && _lines[index].top < line
        ? _lines[index].top
        : line - space;
  }

  int _floor(bool Function(({double top, int at})) below) {
    int left = 0, right = _lines.length;
    while (left < right) {
      final i = (left + right) ~/ 2;
      if (below(_lines[i])) {
        left = i + 1;
      } else {
        right = i;
      }
    }
    return left;
  }

  ReadRange visible(double start, double height) {
    final end = start + height;
    while (!complete && bottom <= end) {
      _extend();
    }
    final first = _floor((v) => v.top <= start + .5) - 1;
    final after = _floor((v) => v.top < end - .5);
    return (
      start: first < 0 ? 0 : _lines[first].at,
      end: after < _lines.length
          ? _lines[after].at
          : _parts.lastOrNull?.end ?? 0,
    );
  }
}

class _Part {
  const _Part(this.start, this.end, this.top, this.height);
  final int start, end;
  final double top, height;
  double get bottom => top + height;
}

class ChapterScroll extends StatefulWidget {
  const ChapterScroll(
    this.layout,
    this.location,
    this.surface,
    this.end,
    this.changed, {
    this.remote,
    this.showContext = false,
    this.endReached,
    super.key,
  });
  final PageLayout layout;
  final bool showContext;
  final ValueChanged<ValueChanged<bool>>? remote;
  final VoidCallback? endReached;
  final int location;
  final Widget Function(int start, int end) surface;
  final Widget end;
  final void Function(ReadRange visible, bool moved) changed;
  @override
  State<ChapterScroll> createState() => _ChapterScroll();
}

class _ChapterScroll extends State<ChapterScroll> {
  final center = GlobalKey();
  late final geometry = _ChapterGeometry(widget.layout);
  late final origin = geometry.indexAt(widget.location);
  late final base = geometry._part(origin)!.top;
  late final scroll = ScrollController(
    initialScrollOffset:
        (widget.showContext
            ? geometry.passagePosition(widget.location)
            : geometry.position(widget.location)) -
        base,
    keepScrollOffset: false,
  );
  int? reported;
  bool queued = false, moved = false;
  int turnId = 0;
  Future<void> turn(bool next) async {
    if (!mounted ||
        !scroll.hasClients ||
        !scroll.position.hasContentDimensions) {
      return;
    }
    final position = scroll.position;
    if (next && position.extentAfter < .5) {
      widget.endReached?.call();
      return;
    }
    if (!next && position.extentBefore < .5) return;
    final to =
        (position.pixels + position.viewportDimension * (next ? .85 : -.85))
            .clamp(position.minScrollExtent, position.maxScrollExtent);
    final step = ++turnId;
    if (MediaQuery.disableAnimationsOf(context)) {
      scroll.jumpTo(to);
    } else {
      await scroll.animateTo(
        to,
        duration: const Duration(milliseconds: 280),
        curve: Curves.easeOutCubic,
      );
    }
    if (!mounted || step != turnId) return;
    queue(true);
    WidgetsBinding.instance.scheduleFrame();
  }

  @override
  void initState() {
    super.initState();
    widget.remote?.call(turn);
    queue(false);
  }

  @override
  void didUpdateWidget(ChapterScroll old) {
    super.didUpdateWidget(old);
    widget.remote?.call(turn);
    if (widget.location != old.location && widget.location != reported) {
      turnId++;
      final target = geometry.position(widget.location) - base;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!mounted || !scroll.hasClients) return;
        reported = null;
        scroll.jumpTo(target);
        queue(false);
      });
    }
  }

  void queue(bool user) {
    moved |= user;
    if (queued) return;
    queued = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      queued = false;
      if (!mounted ||
          !scroll.hasClients ||
          !scroll.position.hasContentDimensions) {
        return;
      }
      final range = geometry.visible(
        base + scroll.offset,
        scroll.position.viewportDimension,
      );
      final changed = moved;
      moved = false;
      if (changed) reported = range.start;
      widget.changed(range, changed);
    });
  }

  @override
  void dispose() {
    scroll.dispose();
    super.dispose();
  }

  Widget? tile(int i) {
    final part = geometry._part(i);
    if (part == null) return null;
    return SizedBox(
      height: part.height,
      child: widget.surface(part.start, part.end),
    );
  }

  @override
  Widget build(BuildContext context) =>
      NotificationListener<ScrollNotification>(
        onNotification: (n) {
          if (n.depth == 0 &&
              n is ScrollUpdateNotification &&
              scroll.hasClients) {
            queue(
              scroll.position.userScrollDirection != ScrollDirection.idle ||
                  n.dragDetails != null,
            );
          }
          return false;
        },
        child: CustomScrollView(
          primary: false,
          physics: widget.remote != null
              ? const NeverScrollableScrollPhysics()
              : null,
          controller: scroll,
          center: center,
          slivers: [
            if (origin > 0)
              SliverList.builder(
                itemCount: origin,
                itemBuilder: (_, i) => tile(origin - i - 1),
              ),
            SliverList.builder(
              key: center,
              itemBuilder: (_, i) => tile(origin + i),
            ),
            SliverToBoxAdapter(child: widget.end),
          ],
        ),
      );
}
