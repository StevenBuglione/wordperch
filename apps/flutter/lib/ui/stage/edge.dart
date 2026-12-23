import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/edge_layout.dart';
import '../haptics.dart';
import 'edge_cover.dart';
import 'edge_painter.dart';
import 'edge_words.dart';
import 'glide.dart';
import 'look.dart';

class EdgePicture extends StatefulWidget {
  const EdgePicture({
    required this.chapters,
    required this.people,
    required this.moments,
    required this.open,
    required this.left,
    this.title,
    super.key,
  });
  final List<EdgeChapter> chapters;
  final List<EdgePerson> people;
  final List<EdgeMoment> moments;
  final String? open, title;
  final double left;

  @override
  State<EdgePicture> createState() => _EdgePictureState();
}

class _EdgePictureState extends State<EdgePicture>
    with TickerProviderStateMixin {
  late final glide = Glide<Object>(this);
  late final arrive = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 2000),
  );
  late final scan = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1900),
  );
  late EdgeLayout layout = EdgeLayout(widget.chapters);
  int? held;
  EdgeMoment? shown;
  bool started = false, filled = false;

  EdgeMoment? get moment =>
      widget.moments.where((m) => m.id == widget.open).firstOrNull;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final scope = StageScope.of(context);
    final still = scope.still;
    if (scope.reading != null && !still) {
      if (!scan.isAnimating) scan.repeat().ignore();
    } else {
      scan.stop();
    }
    if (scope.leaving && started) {
      arrive.animateBack(0, duration: StageLook.moving).ignore();
      return;
    }
    if (started) return;
    started = true;
    _aim(still: true, blank: !still);
    if (still) {
      filled = true;
      arrive.value = 1;
      return;
    }
    arrive.forward().ignore();
    Future<void>.delayed(const Duration(milliseconds: 1150), () {
      if (!mounted) return;
      filled = true;
      _aim(still: StageScope.of(context).still);
    }).ignore();
  }

  @override
  void didUpdateWidget(EdgePicture old) {
    super.didUpdateWidget(old);
    if (old.chapters.length != widget.chapters.length) {
      layout = EdgeLayout(widget.chapters);
    }
    if (filled) _aim(still: StageScope.of(context).still);
  }

  @override
  void dispose() {
    glide.dispose();
    arrive.dispose();
    scan.dispose();
    super.dispose();
  }

  void _aim({required bool still, bool blank = false}) {
    shown = moment ?? shown;
    final two = widget.people.length > 1;
    final next = <Object, double>{'open': moment == null ? 0 : 1};
    final waits = <Object, double>{};
    if (shown case final at?) {
      next['at'] = layout.sliceOf(at.chapter, at.at).toDouble();
    }
    final one = widget.people.isEmpty
        ? null
        : layout.presence(widget.people.first);
    final other = two ? layout.presence(widget.people[1]) : null;
    for (var i = 0; i < layout.slices.length; i++) {
      final a = one?[i] ?? 0, b = other?[i] ?? 0;
      final joined = a > 0 && b > 0;
      double long(double much) => much <= 0
          ? 0
          : two
          ? joined
                ? .5
                : .1 + much * .28
          : .16 + much * .84;
      next[(0, i)] = blank ? 0 : long(a);
      next[(1, i)] = blank ? 0 : long(b);
      next[(2, i)] = blank || !joined ? 0 : 1;
      final delay = i / layout.slices.length * .45;
      for (var k = 0; k < 3; k++) {
        waits[(k, i)] = delay;
      }
    }
    glide.move(
      next,
      still: still,
      waits: waits,
      time: const Duration(milliseconds: 1250),
    );
  }

  EdgeGeometry _geometry(Size size) => EdgeGeometry(
    layout: layout,
    size: size,
    left: widget.left,
    open: held == null ? glide.of('open') : 0,
    at: glide.of('at'),
    lens: held,
    parted: math.min(
      size.height * .5,
      MediaQuery.textScalerOf(context).scale(26) / 26 * 176,
    ),
  );

  void _hold(Offset at, Size size) {
    final next = _geometry(size).nearest(at.dy);
    if (next == held) return;
    Haptics.select();
    setState(() => held = next);
  }

  void _release() {
    final at = held;
    if (at == null) return;
    setState(() => held = null);
    final chapter = layout.slices[at].chapter;
    final visible = widget.people.map((p) => p.id).toSet();
    final near = widget.moments
        .where((m) => m.chapter == chapter)
        .where((m) => visible.isEmpty || m.who.any(visible.contains))
        .toList();
    final scope = StageScope.of(context);
    if (near.isEmpty) {
      scope.touch('chapter:$chapter', chapter, scope.copy.inChapter(chapter));
    } else {
      near.sort(
        (a, b) => (layout.sliceOf(a.chapter, a.at) - at).abs().compareTo(
          (layout.sliceOf(b.chapter, b.at) - at).abs(),
        ),
      );
      scope.touch(near.first.id, chapter, scope.copy.whatHappens);
    }
  }

  @override
  Widget build(BuildContext context) {
    final scope = StageScope.of(context);
    return LayoutBuilder(
      builder: (context, whole) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          AnimatedBuilder(
            animation: arrive,
            builder: (context, child) => Opacity(
              opacity: ((arrive.value - .3) / .3).clamp(0.0, 1.0),
              child: child,
            ),
            child: EdgeHeading(
              layout: layout,
              people: widget.people,
              title: widget.title,
            ),
          ),
          const SizedBox(height: 18),
          Expanded(
            child: LayoutBuilder(
              builder: (context, box) {
                final size = Size(box.maxWidth, math.max(120, box.maxHeight));
                final above = whole.maxHeight - box.maxHeight;
                final wide =
                    size.width - StageLook.margin * 2 - EdgeGeometry.inset + 8;
                final start =
                    scope.book?.translate(0, -above) ??
                    Rect.fromCenter(
                      center: Offset(size.width / 2, size.height * .36),
                      width: 190,
                      height: 275,
                    );
                return GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTapUp: (event) {
                    _hold(event.localPosition, size);
                    _release();
                  },
                  onVerticalDragStart: (event) =>
                      _hold(event.localPosition, size),
                  onVerticalDragUpdate: (event) =>
                      _hold(event.localPosition, size),
                  onVerticalDragEnd: (_) => _release(),
                  onVerticalDragCancel: () => setState(() => held = null),
                  child: AnimatedBuilder(
                    animation: Listenable.merge([glide.clock, arrive, scan]),
                    builder: (context, _) {
                      final geometry = _geometry(size);
                      return Stack(
                        clipBehavior: Clip.none,
                        fit: StackFit.expand,
                        children: [
                          RepaintBoundary(
                            child: CustomPaint(
                              painter: EdgePainter(
                                geometry,
                                glide,
                                scope.look,
                                arrive.value,
                                start: start,
                                here: scope.copy.here,
                                reading: scope.reading,
                                scan: scope.still ? .5 : scan.value,
                              ),
                            ),
                          ),
                          if (scope.cover case final cover?)
                            EdgeCover(cover, arrive.value, start, wide),
                          if (shown case final moment?)
                            EdgeQuote(
                              moment,
                              geometry,
                              held == null ? glide.of('open') : 0,
                            ),
                          if (held case final slice?)
                            EdgeLens(layout, slice, geometry),
                        ],
                      );
                    },
                  ),
                );
              },
            ),
          ),
        ],
      ),
    );
  }
}
