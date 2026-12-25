import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/test_me/book_painter.dart';
import 'line_flight.dart';
import 'props.dart';
import 'questions.dart';
import 'stage.dart';

class BookPlace extends StatefulWidget {
  const BookPlace(this.stage, this.question, this.done, {super.key});
  final BookStage stage;
  final TestQuestion question;
  final SceneDone done;
  @override
  State<BookPlace> createState() => _BookPlaceState();
}

class _BookPlaceState extends State<BookPlace> with TickerProviderStateMixin {
  late final at = AnimationController.unbounded(
    vsync: this,
    value: stage.look.place * .5,
  );
  late final wide = AnimationController.unbounded(vsync: this);
  late final pull = AnimationController.unbounded(vsync: this);
  late final enter = AnimationController.unbounded(vsync: this);
  late final out = AnimationController.unbounded(vsync: this);
  late final lit = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1100),
  );
  late final fly = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1050),
  );
  LineFlight? flight;
  int? given;
  bool touched = false, leaving = false;
  int last = 0;

  BookStage get stage => widget.stage;
  int get chapter => stage.look.chapterAt(at.value);
  int get furthest => stage.look.chapterAt(stage.look.place - .0001);

  @override
  void initState() {
    super.initState();
    at.addListener(_parted);
    wide.addListener(_parted);
    enter.spring(1, BookStage.camera, still: stage.still);
    last = chapter;
    unawaited(_open());
  }

  Future<void> _open() async {
    if (!stage.still) {
      await Future<void>.delayed(const Duration(milliseconds: 520));
    }
    if (mounted) wide.spring(1, UiSpring.sway, still: stage.still);
  }

  double get _gap => 66 / (stage.look.deep * stage.goal.scale);

  void _parted() {
    stage.part([Parting(at.value, _gap * wide.value, reach: .055)]);
    if (chapter != last && given == null) {
      last = chapter;
      Haptics.selection();
    }
  }

  @override
  void dispose() {
    for (final c in [at, wide, pull, enter, out, lit, fly]) {
      c.dispose();
    }
    flight?.dispose();
    super.dispose();
  }

  void _to(double dx) {
    if (given != null) return;
    final u = stage.poses.through(stage.goal, dx);
    final limit = stage.look.place - .004;
    if (u > limit && at.value < limit) Haptics.limit();
    at.value = u.clamp(0.004, limit);
    if (!touched) setState(() => touched = true);
  }

  void _step(int by) {
    if (given != null) return;
    final next = (chapter + by).clamp(1, furthest);
    at.value = math.min(stage.look.middleOf(next), stage.look.place - .004);
    setState(() => touched = true);
  }

  Future<void> _choose() async {
    if (given != null) return;
    setState(() => given = chapter);
    Haptics.press();
    final right = given == widget.question.chapter;
    if (!right) {
      pull.spring(0, UiSpring.release, still: stage.still);
      final far = (given! - widget.question.chapter).abs();
      final feel = SpringDescription.withDurationAndBounce(
        duration: Duration(milliseconds: 620 + math.min(far, 12) * 40),
        bounce: .08,
      );
      at.spring(
        stage.look.middleOf(widget.question.chapter),
        feel,
        still: stage.still,
      );
      if (!stage.still) {
        await Future<void>.delayed(
          Duration(milliseconds: 760 + math.min(far, 12) * 40),
        );
      }
      if (!mounted) return;
    }
    Haptics.open();
    final plan = PagePlan.of(context, stage.size, widget.question.passage);
    setState(() {
      leaving = true;
      flight = Asked.flight(context, widget.question, plan, 128);
    });
    wide.spring(1.7, UiSpring.sheet, still: stage.still);
    out.spring(1, BookStage.page, still: stage.still);
    stage.go(stage.poses.cutAt(stage.goal, plan.cut), feel: BookStage.page);
    if (!stage.still) {
      await Future<void>.delayed(const Duration(milliseconds: 170));
      if (!mounted) return;
      if (flight != null) await fly.forward();
    }
    if (!mounted) return;
    Haptics.set();
    if (stage.still) {
      lit.value = 1;
    } else {
      unawaited(lit.forward());
    }
    widget.done(right: right);
  }

  void _pulled(double dy) {
    if (given != null) return;
    final next = pull.value - dy;
    pull.value = next < 0 ? next * .3 : next;
    if (pull.value > 74) unawaited(_choose());
  }

  void _letGo() {
    if (given == null) pull.spring(0, UiSpring.release, still: stage.still);
  }

  Widget _marker(double x, double cut) {
    final size = stage.size;
    final name = widget.stage.round.name(chapter);
    final width = name.isEmpty ? 104.0 : 188.0;
    final high = name.isEmpty ? 92.0 : 116.0;
    final left = (x - width / 2).clamp(14.0, size.width - width - 14);
    final rise = Curves.easeOut.transform(wide.value.clamp(0, 1));
    return Positioned(
      left: left,
      top: cut - (high + 6) * rise - pull.value,
      width: width,
      height: high + 60,
      child: Semantics(
        slider: true,
        label: 'Chapter',
        value: name.isEmpty ? 'Chapter $chapter' : 'Chapter $chapter, $name',
        increasedValue: 'Chapter ${math.min(chapter + 1, furthest)}',
        decreasedValue: 'Chapter ${math.max(chapter - 1, 1)}',
        onIncrease: () => _step(1),
        onDecrease: () => _step(-1),
        onTap: () => unawaited(_choose()),
        excludeSemantics: true,
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: () => unawaited(_choose()),
          onPanUpdate: (d) {
            if (d.delta.dy.abs() > d.delta.dx.abs()) {
              _pulled(d.delta.dy);
            } else {
              _to(d.globalPosition.dx);
            }
          },
          onPanEnd: (_) => _letGo(),
          child: PaperTab(
            stage.look,
            shade: 1,
            child: Padding(
              padding: const EdgeInsets.fromLTRB(10, 9, 10, 0),
              child: MediaQuery.withClampedTextScaling(
                maxScaleFactor: 1.25,
                child: Column(
                  children: [
                    Text(
                      '$chapter',
                      style: type(
                        50,
                        weight: FontWeight.w700,
                        color: paperInk,
                        tracking: -2.4,
                        height: 1,
                        optical: true,
                      ),
                    ),
                    if (name.isNotEmpty)
                      Padding(
                        padding: const EdgeInsets.only(top: 3),
                        child: Text(
                          name,
                          maxLines: 2,
                          textAlign: TextAlign.center,
                          overflow: TextOverflow.ellipsis,
                          style: type(
                            15,
                            weight: FontWeight.w600,
                            color: paperInk,
                            tracking: -.3,
                            height: 1.12,
                          ),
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
  }

  @override
  Widget build(BuildContext context) {
    final size = stage.size, q = widget.question;
    final plan = PagePlan.of(context, size, q.passage);
    return ListenableBuilder(
      listenable: Listenable.merge([stage, enter, out, lit, pull, fly]),
      builder: (context, _) {
        final t = out.value, eased = t.clamp(0.0, 1.0);
        final pose = stage.pose;
        final cut = stage.poses.cut(pose);
        final x = stage.poses.across(pose, at.value);
        final centreX =
            x + (size.width / 2 - x) * Curves.easeOut.transform(eased);
        final from = stage.poses.cut(stage.poses.edge()) - 40;
        return Stack(
          fit: StackFit.expand,
          children: [
            BookLayer(stage, BookPart.behind),
            if (!leaving)
              ClipRect(
                clipper: _Above(cut + 3),
                child: Stack(children: [_marker(x, cut)]),
              ),
            BookLayer(stage, BookPart.front),
            Positioned(
              left: 0,
              right: 0,
              top: cut - 24,
              bottom: 0,
              child: ExcludeSemantics(
                child: GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onHorizontalDragDown: (d) {},
                  onHorizontalDragStart: (d) => _to(d.globalPosition.dx),
                  onHorizontalDragUpdate: (d) => _to(d.globalPosition.dx),
                  onTapUp: (d) => _to(d.globalPosition.dx),
                ),
              ),
            ),
            Positioned(
              left: 28,
              right: 28,
              top: 128,
              child: Opacity(
                opacity: enter.value.clamp(0, 1),
                child: IgnorePointer(
                  child: ExcludeSemantics(
                    excluding: leaving,
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Asked(
                          q,
                          label: (1 - t * 3).clamp(0, 1),
                          line: flight == null && t < .3,
                        ),
                        const SizedBox(height: 12),
                        AnimatedOpacity(
                          opacity: given == null ? 1 : 0,
                          duration: motion(context, 160),
                          child: Text(
                            touched
                                ? 'Tap the chapter to choose it'
                                : 'Slide through the pages',
                            style: type(
                              17,
                              color: Tones.of(
                                context,
                              ).ink.withValues(alpha: .72),
                              tracking: -.3,
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
            if (leaving)
              ClipRect(
                clipper: _Above(cut + 2),
                child: Stack(
                  children: [
                    Positioned(
                      left: 20 + centreX - size.width / 2,
                      top: from + (plan.top - from) * t,
                      width: plan.width,
                      child: Transform(
                        alignment: Alignment.topCenter,
                        transform: Matrix4.identity()
                          ..setEntry(3, 2, -1 / 1200)
                          ..rotateY(
                            -1.42 * (1 - Curves.easeOutCubic.transform(eased)),
                          )
                          ..scaleByDouble(.8 + .2 * t, .8 + .2 * t, 1, 1),
                        child: Stack(
                          clipBehavior: Clip.none,
                          children: [
                            Positioned(
                              left: 26,
                              top: -44,
                              child: PageLabel(
                                stage.look,
                                'Chapter ${q.chapter}',
                              ),
                            ),
                            PaperPage(
                              plan,
                              folio: 'Read it there',
                              child: LitPassage(
                                q.passage,
                                lit: q.lit,
                                flies: flight != null,
                                near: flight == null ? 1 : fly.value,
                                landed: flight == null || fly.value >= 1,
                                shown: lit.value,
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            if (flight case final flight? when fly.value < 1)
              Positioned.fill(
                child: IgnorePointer(
                  child: CustomPaint(
                    painter: FlightPainter(
                      flight,
                      fly,
                      const AlwaysStoppedAnimation(0),
                    ),
                  ),
                ),
              ),
            if (leaving)
              Positioned(
                left: 28,
                right: 28,
                top: 120,
                child: Opacity(
                  opacity: (flight == null ? t * 3 - 1.8 : fly.value * 3 - 1.4)
                      .clamp(0, 1),
                  child: Verdict(
                    right: given == q.chapter,
                    also: given == q.chapter ? '' : 'You said Chapter $given.',
                  ),
                ),
              ),
          ],
        );
      },
    );
  }
}

class _Above extends CustomClipper<Rect> {
  const _Above(this.line);
  final double line;
  @override
  Rect getClip(Size size) => Rect.fromLTRB(-40, -400, size.width + 40, line);
  @override
  bool shouldReclip(_Above old) => old.line != line;
}
