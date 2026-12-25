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

class BookVoice extends StatefulWidget {
  const BookVoice(this.stage, this.question, this.done, {super.key});
  final BookStage stage;
  final TestQuestion question;
  final SceneDone done;
  @override
  State<BookVoice> createState() => _BookVoiceState();
}

class _BookVoiceState extends State<BookVoice> with TickerProviderStateMixin {
  late final lifts = [
    for (final _ in widget.question.choices)
      AnimationController.unbounded(vsync: this),
  ];
  late final enter = AnimationController.unbounded(vsync: this);
  late final out = AnimationController.unbounded(vsync: this);
  late final lit = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1100),
  );
  late final loose = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 780),
  );
  late final fly = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1050),
  );
  LineFlight? flight;
  int? given;
  bool ticked = false, landed = false;

  BookStage get stage => widget.stage;
  int get right =>
      widget.question.choices.indexWhere((c) => c.id == widget.question.answer);
  static const _pull = 86.0;
  static const _leans = [-.05, .018, .06, -.02];
  static const _rests = [0.0, 14.0, -6.0, 8.0];

  @override
  void initState() {
    super.initState();
    enter.spring(1, BookStage.camera, still: stage.still);
  }

  @override
  void dispose() {
    for (final c in [...lifts, enter, out, lit, loose, fly]) {
      c.dispose();
    }
    flight?.dispose();
    super.dispose();
  }

  void _drag(int i, double by) {
    if (given != null) return;
    final next = lifts[i].value - by;
    lifts[i].value = next < 0
        ? next * .3
        : next > _pull
        ? _pull + (next - _pull) * .7
        : next;
    final past = lifts[i].value > _pull;
    if (past != ticked) {
      ticked = past;
      Haptics.selection();
    }
  }

  void _drop(int i) {
    if (given != null) return;
    ticked = false;
    if (lifts[i].value > _pull * .6) {
      unawaited(_choose(i));
    } else {
      lifts[i].spring(0, UiSpring.release, still: stage.still);
    }
  }

  Future<void> _choose(int i) async {
    if (given != null) return;
    setState(() => given = i);
    if (i != right) {
      Haptics.press();
      if (stage.still) {
        loose.value = 1;
      } else {
        await loose.forward();
      }
      if (!mounted) return;
    }
    Haptics.open();
    lifts[right].spring(_pull, UiSpring.touch, still: stage.still);
    out.spring(1, BookStage.page, still: stage.still);
    final plan = PagePlan.of(context, stage.size, widget.question.passage);
    stage.go(
      stage.poses.cutAt(stage.poses.front(), plan.cut, wide: plan.width * 1.03),
      feel: BookStage.page,
    );
    setState(() {
      landed = true;
      flight = Asked.flight(context, widget.question, plan, 128);
    });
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
    widget.done(right: i == right);
  }

  Widget _tab(int i, double high) {
    final choice = widget.question.choices[i];
    return Semantics(
      button: true,
      label: choice.text,
      excludeSemantics: true,
      onTap: () => unawaited(_choose(i)),
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTapDown: (_) {
          if (given == null) {
            lifts[i].spring(10, UiSpring.touch, still: stage.still);
          }
        },
        onTapCancel: () {
          if (given == null && lifts[i].value < 12) {
            lifts[i].spring(0, UiSpring.release, still: stage.still);
          }
        },
        onTap: () => unawaited(_choose(i)),
        onVerticalDragUpdate: (d) => _drag(i, d.delta.dy),
        onVerticalDragEnd: (_) => _drop(i),
        onVerticalDragCancel: () => _drop(i),
        child: PaperTab(
          stage.look,
          shade: i,
          child: SizedBox(
            height: high,
            child: Padding(
              padding: const EdgeInsets.fromLTRB(10, 16, 10, 0),
              child: Column(
                children: [
                  Text(
                    choice.text,
                    textAlign: TextAlign.center,
                    maxLines: 4,
                    overflow: TextOverflow.ellipsis,
                    style: type(
                      17,
                      weight: FontWeight.w600,
                      color: paperInk,
                      tracking: -.4,
                      height: 1.14,
                    ),
                  ),
                ],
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
    final count = q.choices.length;
    const side = 46.0, gap = 7.0;
    final wide = (size.width - side * 2 - gap * (count - 1)) / count;
    final grown = MediaQuery.textScalerOf(context).scale(17) / 17;
    final rise = 82.0 + 70 * (grown - 1).clamp(0, 1.4);
    final plan = PagePlan.of(context, size, q.passage);
    return ListenableBuilder(
      listenable: Listenable.merge([
        stage,
        enter,
        out,
        lit,
        loose,
        fly,
        ...lifts,
      ]),
      builder: (context, _) {
        final t = out.value;
        final cut = stage.poses.cut(stage.poses.front());
        final small = stage.poses.front().scale / plan.width * .92;
        final scale =
            small + (1 - small) * Curves.easeInOut.transform(t.clamp(0, 1));
        final top = cut + 22 + (plan.top - cut - 22) * t;
        final settled = given != null && landed;
        Widget page() => Positioned(
          left: plan.left,
          top: top,
          width: plan.width,
          child: Transform.scale(
            scale: scale,
            alignment: Alignment.topCenter,
            child: Transform(
              alignment: Alignment.topCenter,
              transform: Matrix4.identity()
                ..setEntry(3, 2, -1 / 1400)
                ..rotateX(-.3 * (1 - t.clamp(0, 1.2))),
              child: Stack(
                clipBehavior: Clip.none,
                children: [
                  Positioned(
                    left: 26,
                    top: -44,
                    child: PageLabel(stage.look, q.choices[right].text),
                  ),
                  PaperPage(
                    plan,
                    folio: 'Chapter ${q.chapter}',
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
        );

        return Stack(
          fit: StackFit.expand,
          children: [
            BookLayer(stage, BookPart.behind),
            for (var i = 0; i < count; i++)
              if (!(settled && i == right))
                _placedTab(i, side + i * (wide + gap), cut, wide, rise),
            if (settled) page(),
            BookLayer(stage, BookPart.front),
            Positioned(
              left: 28,
              right: 28,
              top: 128,
              child: Opacity(
                opacity: enter.value.clamp(0, 1),
                child: IgnorePointer(
                  ignoring: settled,
                  child: ExcludeSemantics(
                    excluding: settled,
                    child: Asked(
                      q,
                      label: (1 - t * 3).clamp(0, 1),
                      line: flight == null && t < .3,
                    ),
                  ),
                ),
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
            if (settled)
              Positioned(
                left: 28,
                right: 28,
                top: 120,
                child: Opacity(
                  opacity: (flight == null ? t * 3 - 1.8 : fly.value * 3 - 1.4)
                      .clamp(0, 1),
                  child: Verdict(
                    right: given == right,
                    also: given == right
                        ? ''
                        : 'You said ${q.choices[given!].text}.',
                  ),
                ),
              ),
          ],
        );
      },
    );
  }

  Widget _placedTab(int i, double x, double cut, double wide, double rise) {
    final tumbling = given == i && i != right;
    final sunk = given != null && !tumbling && landed;
    final arrive = (enter.value * 1.5 - i * .18).clamp(0.0, 1.2);
    final lift = lifts[i].value;
    final fall = tumbling ? loose.value : 0.0;
    final drop = fall < .32
        ? -120 * Curves.easeOut.transform(fall / .32)
        : -120 + 900 * math.pow((fall - .32) / .68, 2);
    final y =
        cut -
        (rise + _rests[i % 4]) * arrive -
        lift +
        (sunk
            ? (stage.poses.cut(stage.pose) - cut) +
                  rise * 1.6 * out.value.clamp(0, 1)
            : 0) +
        drop;
    return Positioned(
      left: x + (tumbling ? 30 * fall : 0),
      top: y,
      width: wide,
      height: rise + 190,
      child: Transform.rotate(
        angle: _leans[i % 4] * (1 - lift / 300) + fall * .5,
        alignment: Alignment.bottomCenter,
        child: _tab(i, rise + 190),
      ),
    );
  }
}
