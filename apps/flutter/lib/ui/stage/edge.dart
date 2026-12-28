import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/edge_layout.dart';
import '../haptics.dart';
import 'copy.dart';
import 'edge_cover.dart';
import 'edge_painter.dart';
import 'edge_words.dart';
import 'glide.dart';
import 'keys.dart';
import 'look.dart';

class EdgePicture extends StatefulWidget {
  const EdgePicture({
    required this.chapters,
    required this.people,
    required this.moments,
    required this.left,
    this.open,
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
    duration: const Duration(milliseconds: 2100),
  );
  late final stir = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 2600),
  );
  late EdgeLayout layout = EdgeLayout(widget.chapters);
  List<double> presence = const [];
  List<EdgeRun> runs = const [];
  int? held;
  bool started = false, filled = false;

  EdgeMoment? get moment =>
      widget.moments.where((m) => m.id == widget.open).firstOrNull;

  int? get chapter => switch (held) {
    final slice? => layout.slices[slice].chapter,
    _ => moment?.chapter,
  };

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final scope = StageScope.of(context);
    final still = scope.still;
    if (scope.reading != null && !still) {
      if (!stir.isAnimating) stir.repeat().ignore();
    } else {
      stir.stop();
    }
    if (scope.leaving && started) {
      arrive.animateBack(0, duration: StageLook.moving).ignore();
      return;
    }
    if (started) {
      if (filled) _aim(still: still);
      return;
    }
    started = true;
    _measure();
    final open = still || scope.settled;
    _aim(still: true, blank: !open);
    if (open) {
      filled = true;
      arrive.value = 1;
      return;
    }
    arrive.forward().ignore();
    Future<void>.delayed(const Duration(milliseconds: 1350), () {
      if (!mounted) return;
      filled = true;
      _aim(still: StageScope.of(context).still);
    }).ignore();
  }

  @override
  void didUpdateWidget(EdgePicture oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.chapters.length != widget.chapters.length) {
      layout = EdgeLayout(widget.chapters);
      held = null;
    }
    if (oldWidget.open != widget.open ||
        oldWidget.people.map((p) => p.id).join() !=
            widget.people.map((p) => p.id).join()) {
      held = null;
    }
    _measure();
    if (filled) _aim(still: StageScope.of(context).still);
  }

  @override
  void dispose() {
    glide.dispose();
    arrive.dispose();
    stir.dispose();
    super.dispose();
  }

  void _measure() {
    final people = widget.people;
    presence = [for (var i = 0; i < layout.slices.length; i++) 0];
    if (people.isNotEmpty) presence = layout.presence(people.first);
    if (people.length > 1) {
      final other = layout.presence(people[1]);
      presence = [
        for (var i = 0; i < presence.length; i++)
          presence[i] > 0 && other[i] > 0 ? math.max(presence[i], other[i]) : 0,
      ];
    }
    runs = layout.runs(presence);
  }

  void _aim({
    required bool still,
    bool blank = false,
    Duration time = const Duration(milliseconds: 1250),
  }) {
    final reading = StageScope.of(context).reading;
    final at = chapter;
    final toward = at ?? reading;
    final next = <Object, double>{
      'open': at != null
          ? 1
          : reading != null
          ? .55
          : 0,
      'words': _saying == null ? 0 : 1,
    };
    if (toward != null) {
      next['at'] =
          held?.toDouble() ??
          (moment == null
              ? layout.middle(toward, presence)
              : layout.sliceOf(toward, moment!.at).toDouble());
    }
    final people = widget.people;
    final one = people.isEmpty ? null : layout.presence(people.first);
    final other = people.length > 1 ? layout.presence(people[1]) : null;
    final waits = <Object, double>{};
    for (var i = 0; i < layout.slices.length; i++) {
      double much(double value) => blank || value <= 0 ? 0 : .5 + value * .5;
      next[(0, i)] = much(one?[i] ?? 0);
      next[(1, i)] = much(other?[i] ?? 0);
      next[(2, i)] = at == null || layout.slices[i].chapter == at ? 1 : 0;
      if (filled && glide.goal((0, i)) == 0) {
        waits[(0, i)] = i / layout.slices.length * .4;
      }
    }
    glide.move(next, still: still, waits: waits, time: time);
  }

  EdgeSaying? get _saying {
    if (held case final slice?) {
      final number = layout.slices[slice].chapter;
      final title = layout.chapters.firstWhere((c) => c.number == number).title;
      return title.isEmpty ? null : (words: title, quoted: false);
    }
    final open = moment;
    return open == null ? null : (words: open.quote, quoted: true);
  }

  void _hold(Offset at, EdgeGeometry geometry) {
    if (layout.slices.isEmpty) return;
    final from = at - geometry.root;
    final angle = math.atan2(-from.dy, from.dx) * 180 / math.pi;
    final next = EdgeFan(
      layout.slices.length,
      left: widget.left,
    ).nearest(angle.clamp(0, 180));
    if (next == held) return;
    final before = held;
    if (before == null ||
        layout.slices[before].chapter != layout.slices[next].chapter) {
      Haptics.selection();
    }
    setState(() => held = next);
    _aim(
      still: StageScope.of(context).still,
      time: const Duration(milliseconds: 420),
    );
  }

  void _drop() {
    setState(() => held = null);
    _aim(still: StageScope.of(context).still);
  }

  int? _beside(int way) {
    final numbers = [for (final chapter in layout.chapters) chapter.number];
    if (numbers.isEmpty) return null;
    final now = numbers.indexOf(chapter ?? -1);
    final next = now < 0 ? (way > 0 ? 0 : numbers.length - 1) : now + way;
    return next < 0 || next >= numbers.length ? null : numbers[next];
  }

  void _step(int way) {
    final next = _beside(way);
    if (next == null) return;
    Haptics.selection();
    setState(() => held = layout.middle(next, presence).round());
    _aim(still: StageScope.of(context).still);
  }

  String _read(StageCopy copy, int? number) {
    if (number == null) return copy.read(layout.chapters.length);
    final titled = layout.chapters.where((c) => c.number == number);
    final title = titled.firstOrNull?.title ?? '';
    return [copy.chapter(number), if (title.isNotEmpty) title].join('. ');
  }

  void _release() {
    if (held case final at? when StageScope.of(context).asks) _ask(at);
  }

  List<EdgeMoment> _near(int chapter) {
    final visible = widget.people.map((p) => p.id).toSet();
    return widget.moments
        .where((m) => m.chapter == chapter)
        .where((m) => visible.isEmpty || m.who.any(visible.contains))
        .toList();
  }

  void _ask(int at) {
    final chapter = layout.slices[at].chapter;
    final near = _near(chapter);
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

  Widget _spoken(StageScope scope, Widget book) {
    final (before, after) = (_beside(-1), _beside(1));
    if (before == null && after == null) return book;
    final at = held;
    final asked = at == null || !scope.asks
        ? null
        : _near(layout.slices[at].chapter).isEmpty
        ? scope.copy.inChapter(layout.slices[at].chapter)
        : scope.copy.whatHappens;
    return Semantics(
      container: true,
      slider: true,
      label: scope.copy.chapters,
      value: _read(scope.copy, chapter),
      increasedValue: after == null ? null : _read(scope.copy, after),
      decreasedValue: before == null ? null : _read(scope.copy, before),
      onIncrease: after == null ? null : () => _step(1),
      onDecrease: before == null ? null : () => _step(-1),
      hint: asked,
      onTap: asked == null ? null : _release,
      child: StageKeys(
        turn: _step,
        press: asked == null ? null : _release,
        radius: 28,
        child: book,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, box) => MediaQuery.withClampedTextScaling(
        maxScaleFactor: box.maxHeight < 430 ? 1.25 : StageLook.largest,
        child: Builder(builder: (context) => _whole(context, box.biggest)),
      ),
    );
  }

  Widget _whole(BuildContext context, Size whole) {
    final scope = StageScope.of(context);
    final scaler = MediaQuery.textScalerOf(context);
    final number = chapter;
    final heading = EdgeHeading(
      layout: layout,
      people: widget.people,
      title: widget.title,
      low: whole.height < 430,
      chapter: number == null ? null : scope.copy.chapter(number),
    );
    final named = heading.named(
      scope.look,
      whole.width - StageLook.margin * 2,
      scaler,
    );
    final least =
        math.max(scaler.scale(42), named) + scaler.scale(17) * 1.4 + 40;
    final speaks = widget.open != null || held != null;
    final needed = least + (speaks ? scaler.scale(66) + 26 : 0);
    final room = whole.height - needed;
    final crowded = speaks && room < 100;
    final tall = crowded
        ? 1.0
        : math.max(
            speaks ? 100.0 : math.min(150.0, whole.height),
            math.min((whole.width - 28) / 2.12 * 1.88, room),
          );
    final above = math.max(0.0, whole.height - tall);
    final geometry = EdgeGeometry(Size(whole.width, tall));
    final start =
        scope.book?.translate(0, -above) ??
        Rect.fromCenter(
          center: Offset(whole.width / 2, tall * .3),
          width: 150,
          height: 217,
        );
    final free = Size(
      whole.width - StageLook.margin * 2,
      math.max(0, above - least - 22),
    );
    EdgeSet put(EdgeSaying saying) => setSaying(
      saying,
      free,
      scope.look,
      scaler,
      Localizations.localeOf(context).languageCode,
    );
    final said = _saying;
    final set = said == null ? null : put(said);
    final deepest = set?.tall ?? 0;
    final alone = math.max(0.0, above - least - 14) * .86;
    final told = math.max(0.0, free.height - deepest) * .5;
    return AnimatedBuilder(
      animation: Listenable.merge([glide.clock, arrive, stir]),
      builder: (context, _) {
        final risen = glide.of('words');
        final open = glide.of('open');
        final spread = EdgeCover.spread(arrive.value);
        return Stack(
          fit: StackFit.expand,
          clipBehavior: Clip.none,
          children: [
            Positioned(
              top: 0,
              left: 0,
              right: 0,
              height: above,
              child: Opacity(
                opacity: ((arrive.value - .42) / .3).clamp(0.0, 1.0),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    SizedBox(height: alone + (told - alone) * risen),
                    heading,
                    const SizedBox(height: 22),
                    Expanded(child: ClipRect(child: EdgeSlot(set))),
                  ],
                ),
              ),
            ),
            if (!crowded)
              Positioned(
                left: 0,
                right: 0,
                bottom: 0,
                height: tall,
                child: _spoken(
                  scope,
                  GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    excludeFromSemantics: true,
                    onTapUp: (event) {
                      final before = chapter;
                      _hold(event.localPosition, geometry);
                      if (chapter == before && before != null) return _drop();
                      _release();
                    },
                    onPanStart: (event) => _hold(event.localPosition, geometry),
                    onPanUpdate: (event) =>
                        _hold(event.localPosition, geometry),
                    onPanEnd: (_) => _release(),
                    onPanCancel: _drop,
                    child: Stack(
                      clipBehavior: Clip.none,
                      fit: StackFit.expand,
                      children: [
                        RepaintBoundary(
                          child: CustomPaint(
                            painter: EdgePainter(
                              geometry,
                              layout,
                              EdgeFan(
                                layout.slices.length,
                                left: widget.left,
                                at: glide.of('at'),
                                open: open,
                                spread: spread,
                              ),
                              glide,
                              scope.look,
                              spread: spread,
                              shown: scope.cover == null
                                  ? (arrive.value * 4).clamp(0, 1)
                                  : EdgeCover.shown(arrive.value),
                              open: open,
                              runs: runs,
                              scaler: scaler,
                              stirred: scope.reading,
                              stir: stir.value,
                            ),
                          ),
                        ),
                        if (scope.cover case final cover?)
                          EdgeCover(cover, arrive.value, start, geometry),
                      ],
                    ),
                  ),
                ),
              ),
          ],
        );
      },
    );
  }
}
