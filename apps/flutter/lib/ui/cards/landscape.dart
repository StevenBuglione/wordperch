import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../glass_surface.dart';
import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'landscape_paint.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';

class Landscape extends StatefulWidget {
  const Landscape({
    required this.title,
    required this.chapters,
    required this.lights,
    required this.threads,
    required this.place,
    required this.chapter,
    required this.thread,
    required this.goTo,
    required this.follow,
    this.read,
    this.quiet = false,
    super.key,
  });
  final String title;
  final List<Fields> chapters, lights, threads;
  final int place, chapter;
  final String thread;
  final ValueChanged<int> goTo;
  final ValueChanged<String> follow;
  final VoidCallback? read;
  final bool quiet;
  @override
  State<Landscape> createState() => _LandscapeState();
}

class _LandscapeState extends State<Landscape> with TickerProviderStateMixin {
  late final fly = AnimationController(vsync: this);
  late final trace = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1500),
  );
  double zoom = 1, at = 0;
  double _zoomFrom = 1, _zoomTo = 1, _atFrom = 0, _atTo = 0;
  double _pinch = 1;
  int light = -1;
  bool moved = false;

  int get total => widget.chapters.length;

  @override
  void initState() {
    super.initState();
    at = total / 2;
    fly.addListener(() {
      final t = Curves.easeInOutCubic.transform(fly.value);
      final dip =
          math.sin(t * math.pi) * (_zoomFrom > 2 && _zoomTo > 2 ? 1 : 0);
      setState(() {
        zoom =
            math.exp(
              math.log(_zoomFrom) +
                  (math.log(_zoomTo) - math.log(_zoomFrom)) * t,
            ) *
            (1 - dip * .35);
        at = _atFrom + (_atTo - _atFrom) * t;
      });
    });
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) aim(widget.chapter, 2200);
    });
    if (widget.thread.isNotEmpty) trace.value = 1;
  }

  @override
  void didUpdateWidget(Landscape old) {
    super.didUpdateWidget(old);
    if (old.chapter != widget.chapter) {
      light = -1;
      aim(widget.chapter, 1300);
    }
    if (old.thread != widget.thread) {
      light = -1;
      if (widget.thread.isEmpty) {
        trace.reverse();
      } else {
        trace.forward(from: 0);
      }
    }
  }

  @override
  void dispose() {
    fly.dispose();
    trace.dispose();
    super.dispose();
  }

  void aim(int chapter, int ms) {
    _zoomFrom = zoom;
    _atFrom = at;
    _zoomTo = chapter < 1 ? 1 : 7.5;
    _atTo = chapter < 1 ? total / 2 : chapter - .5;
    fly
      ..duration = motion(context, ms)
      ..forward(from: 0);
  }

  void hold() {
    final reach = total / 2 / zoom;
    zoom = zoom.clamp(1.0, 12.0);
    at = at.clamp(
      math.min(reach, total / 2),
      math.max(total - reach, total / 2),
    );
  }

  void settle() {
    if (zoom < 2.2 && widget.chapter != 0) return widget.goTo(0);
    if (zoom >= 4.5) {
      final next = (at.floor() + 1).clamp(1, widget.place);
      if (next == widget.chapter) {
        aim(next, 500);
      } else {
        widget.goTo(next);
      }
    }
  }

  List<Fields> get marks => widget.thread.isEmpty
      ? widget.lights
      : widget.threads
                .where((t) => t.text('name') == widget.thread)
                .firstOrNull
                ?.rows('hits') ??
            const [];

  Color get tone => widget.thread.isEmpty
      ? const Color(0xffffd27a)
      : Color(
          widget.threads
                  .where((t) => t.text('name') == widget.thread)
                  .firstOrNull
                  ?.whole('color') ??
              0xffff5a4d,
        );

  void tap(Offset point, Size size) {
    final view = LandView(size, total, zoom, at, widget.chapters);
    var best = -1;
    var near = 34.0;
    for (final (i, mark) in marks.indexed) {
      final away = (view.mark(mark) - point).distance;
      if (away < near) {
        near = away;
        best = i;
      }
    }
    Haptics.selection();
    if (best >= 0) {
      setState(() => light = best);
      return;
    }
    final chapter = view.chapterAt(point.dx);
    if (chapter > widget.place) return;
    if (zoom > 4 && chapter == widget.chapter) {
      widget.goTo(0);
    } else {
      widget.goTo(chapter);
    }
  }

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    final tint = BookTint.of(context);
    final close = zoom > 3.6;
    final chapter = (close ? at.floor() + 1 : widget.place).clamp(1, total);
    final picked = light < 0 ? null : marks.elementAtOrNull(light);
    return LayoutBuilder(
      builder: (context, box) {
        final size = box.biggest;
        return Stack(
          fit: StackFit.expand,
          children: [
            Listener(
              onPointerSignal: (signal) {
                if (signal is! PointerScrollEvent) return;
                setState(() {
                  zoom *= math.exp(-signal.scrollDelta.dy / 420);
                  hold();
                });
              },
              child: GestureDetector(
                onTapUp: (d) => tap(d.localPosition, size),
                onScaleStart: (_) {
                  fly.stop();
                  _pinch = zoom;
                },
                onScaleUpdate: (d) => setState(() {
                  zoom = _pinch * d.scale;
                  at -= d.focalPointDelta.dx / (size.width / total * zoom);
                  hold();
                }),
                onScaleEnd: (_) => settle(),
                child: Ambient(
                  seconds: 24,
                  builder: (context, turn, _) => AnimatedBuilder(
                    animation: trace,
                    builder: (context, _) => CustomPaint(
                      size: size,
                      painter: LandscapePainter(
                        view: LandView(size, total, zoom, at, widget.chapters),
                        marks: marks,
                        picked: light,
                        place: widget.place,
                        turn: turn,
                        trace: widget.thread.isEmpty ? 0 : trace.value,
                        tone: tone,
                        tint: tint,
                      ),
                    ),
                  ),
                ),
              ),
            ),
            if (!widget.quiet)
              Positioned(
                top: safe.top + 58,
                left: 24,
                right: 24,
                child: IgnorePointer(child: _heading(chapter, close)),
              ),
            Positioned(
              left: 14,
              right: 14,
              bottom: safe.bottom + (widget.quiet ? 194 : 12),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                mainAxisSize: MainAxisSize.min,
                spacing: 12,
                children: [
                  AnimatedSize(
                    duration: motion(context, 320),
                    curve: curve,
                    alignment: Alignment.bottomCenter,
                    child: picked == null
                        ? const SizedBox(width: double.infinity)
                        : _quote(picked),
                  ),
                  if (!widget.quiet) ...[
                    _chips(),
                    if (close && widget.read != null)
                      BigButton('Open Chapter $chapter', widget.read!),
                  ],
                ],
              ),
            ),
          ],
        );
      },
    );
  }

  Widget _heading(int chapter, bool close) => AnimatedSwitcher(
    duration: motion(context, 300),
    child: Column(
      key: ValueKey(close ? chapter : 0),
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        SizedBox(
          width: double.infinity,
          child: Text(
            close ? widget.chapters[chapter - 1].text('name') : widget.title,
            style: type(
              close ? 30 : 38,
              weight: FontWeight.w700,
              tracking: -1,
              height: 1.08,
            ),
          ),
        ),
        const SizedBox(height: 6),
        Text(
          close
              ? 'Chapter $chapter · ${widget.chapters[chapter - 1].text('note')}'
              : 'You’re in Chapter ${widget.place}. The rest is in fog.',
          style: type(16, color: const Color(0xffd8d2dc), height: 1.35),
        ),
      ],
    ),
  );

  Widget _quote(Fields mark) => Entrance(
    key: ValueKey(mark),
    child: GestureDetector(
      onTap: () => setState(() => light = -1),
      child: GlassSurface(
        radius: 24,
        overArtwork: true,
        child: Padding(
          padding: const EdgeInsets.fromLTRB(20, 16, 20, 16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 8,
            children: [
              Text(
                mark.text('text'),
                style: type(18, book: true, height: 1.38, optical: true),
              ),
              Text(
                'Chapter ${mark.whole('chapter')}',
                style: type(14, weight: FontWeight.w600, color: tone),
              ),
            ],
          ),
        ),
      ),
    ),
  );

  Widget _chips() => SizedBox(
    height: 44,
    child: ListView(
      scrollDirection: Axis.horizontal,
      clipBehavior: Clip.none,
      children: [
        for (final name in ['', for (final t in widget.threads) t.text('name')])
          Padding(
            padding: const EdgeInsets.only(right: 8),
            child: GestureDetector(
              onTap: () {
                Haptics.selection();
                widget.follow(name);
              },
              child: AnimatedContainer(
                duration: motion(context, 220),
                alignment: Alignment.center,
                padding: const EdgeInsets.symmetric(horizontal: 16),
                decoration: BoxDecoration(
                  color: widget.thread == name
                      ? Colors.white
                      : const Color(0xb3221f27),
                  borderRadius: BorderRadius.circular(24),
                ),
                child: Text(
                  name.isEmpty ? 'My highlights' : name,
                  style: type(
                    15,
                    weight: FontWeight.w600,
                    color: widget.thread == name ? Colors.black : Colors.white,
                  ),
                ),
              ),
            ),
          ),
      ],
    ),
  );
}
