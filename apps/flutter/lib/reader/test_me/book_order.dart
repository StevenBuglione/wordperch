import 'dart:async';

import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/test_me/book_painter.dart';
import '../../ui/test_me/book_poses.dart';
import 'props.dart';
import 'questions.dart';
import 'stage.dart';

double lyingTop(BuildContext context, TestQuestion q) =>
    Asked.titleFoot(context, q, 34) + 16;

class BookOrder extends StatefulWidget {
  const BookOrder(
    this.stage,
    this.question,
    this.answer,
    this.done, {
    super.key,
  });
  final BookStage stage;
  final TestQuestion question;
  final List<String> answer;
  final SceneDone done;
  @override
  State<BookOrder> createState() => _BookOrderState();
}

class _BookOrderState extends State<BookOrder> with TickerProviderStateMixin {
  late final order = [...widget.question.choices];
  late final given = <String>[];
  late final spots = {
    for (final (i, c) in order.indexed)
      c.id: AnimationController.unbounded(vsync: this, value: i.toDouble()),
  };
  late final enter = AnimationController.unbounded(vsync: this);
  late final sorted = AnimationController.unbounded(vsync: this);
  late final out = AnimationController.unbounded(vsync: this);
  late final lit = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1100),
  );
  String? held;
  double grip = 0;
  bool checked = false, leaving = false;

  BookStage get stage => widget.stage;
  double top = 0, step = 0, lid = 0;

  @override
  void initState() {
    super.initState();
    for (final c in [enter, ...spots.values]) {
      c.addListener(_part);
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    lid = lyingTop(context, widget.question);
    final poses = BookPoses(stage.look, stage.size);
    top = poses.lyingLine(poses.lyingUnder(lid), 0) + 12;
    step = ((stage.size.height - 128 - top) / order.length).clamp(0, 112);
    if (enter.value == 0 && !enter.isAnimating) {
      enter.spring(1, BookStage.camera, still: stage.still);
    }
  }

  @override
  void dispose() {
    for (final c in [enter, sorted, out, lit, ...spots.values]) {
      c.dispose();
    }
    super.dispose();
  }

  double _line(double spot) => top + step * (spot + .5);

  void _part() {
    final poses = BookPoses(stage.look, stage.size);
    final from = poses.lyingLine(stage.goal, 0);
    final to = poses.lyingLine(stage.goal, 1);
    stage.part([
      for (final spot in spots.values)
        Parting(
          ((_line(spot.value) - from) / (to - from)).clamp(0, 1),
          .034 * enter.value.clamp(0, 1.2),
          reach: 20,
        ),
    ]);
  }

  void _lift(String id, Offset at) {
    if (checked) return;
    Haptics.press();
    setState(() {
      held = id;
      grip = at.dy - _line(spots[id]!.value);
    });
  }

  void _move(Offset at) {
    final id = held;
    if (id == null) return;
    final spot = ((at.dy - grip - top) / step - .5).clamp(
      -.35,
      order.length - .65,
    );
    spots[id]!.value = spot;
    final next = spot.round().clamp(0, order.length - 1);
    final now = order.indexWhere((c) => c.id == id);
    if (next != now) _shuffle(now, next, held: id);
  }

  void _shuffle(int from, int to, {String? held}) {
    Haptics.selection();
    setState(() => order.insert(to, order.removeAt(from)));
    _settle(except: held);
  }

  void _settle({String? except}) {
    for (final (i, c) in order.indexed) {
      if (c.id != except) {
        spots[c.id]!.spring(i.toDouble(), UiSpring.slide, still: stage.still);
      }
    }
  }

  void _drop() {
    if (held == null) return;
    Haptics.set();
    setState(() => held = null);
    _settle();
  }

  Future<void> _check() async {
    if (checked) return;
    given.addAll(order.map((c) => c.id));
    final right = [
      for (var i = 0; i < given.length; i++) given[i] == widget.answer[i],
    ].every((same) => same);
    setState(() {
      checked = true;
      order.sort(
        (a, b) =>
            widget.answer.indexOf(a.id).compareTo(widget.answer.indexOf(b.id)),
      );
    });
    Haptics.press();
    if (!stage.still) {
      await Future<void>.delayed(const Duration(milliseconds: 180));
      if (!mounted) return;
    }
    for (final (i, c) in order.indexed) {
      spots[c.id]!.spring(
        i.toDouble(),
        SpringDescription.withDurationAndBounce(
          duration: Duration(milliseconds: 520 + i * 70),
          bounce: .16,
        ),
        still: stage.still,
      );
    }
    sorted.spring(1, UiSpring.sheet, still: stage.still);
    if (!stage.still) {
      await Future<void>.delayed(const Duration(milliseconds: 1500));
      if (!mounted) return;
    }
    Haptics.open();
    setState(() => leaving = true);
    out.spring(1, BookStage.page, still: stage.still);
    stage.go(
      stage.goal.moved(Offset(0, _plan().cut - lid)),
      feel: BookStage.page,
    );
    if (!stage.still) {
      await Future<void>.delayed(const Duration(milliseconds: 460));
      if (!mounted) return;
      unawaited(lit.forward());
    } else {
      lit.value = 1;
    }
    Haptics.set();
    widget.done(right: right);
  }

  static const rowTop = 176.0;
  double get row => 44.0 * MediaQuery.textScalerOf(context).scale(15) / 15 + 4;
  PagePlan _plan() => PagePlan.of(
    context,
    stage.size,
    widget.question.passage,
    top: rowTop + row * order.length + 14,
    least: 0,
  );

  static const _nth = ['first', 'second', 'third', 'last'];

  Widget _slip(TestChoice choice, double small) {
    final at = order.indexWhere((c) => c.id == choice.id);
    final was = given.indexOf(choice.id);
    final moved = checked && was != at;
    final lifted = held == choice.id;
    final named = widget.question.choices.any(
      (c) => c.chapter != choice.chapter,
    );
    return Semantics(
      button: true,
      label:
          '${choice.text}. ${at + 1} of ${order.length}'
          '${moved ? '. You put it ${_nth[was]}' : ''}',
      excludeSemantics: true,
      customSemanticsActions: checked
          ? null
          : {
              if (at > 0)
                const CustomSemanticsAction(label: 'Move earlier'): () =>
                    _shuffle(at, at - 1),
              if (at < order.length - 1)
                const CustomSemanticsAction(label: 'Move later'): () =>
                    _shuffle(at, at + 1),
            },
      child: Listener(
        onPointerDown: (d) => _lift(choice.id, d.position),
        onPointerMove: (d) => _move(d.position),
        onPointerUp: (_) => _drop(),
        onPointerCancel: (_) => _drop(),
        behavior: HitTestBehavior.opaque,
        child: AnimatedScale(
          scale: lifted ? 1.045 : 1,
          duration: motion(context, 180),
          curve: curve,
          child: PaperTab(
            stage.look,
            shade: at,
            hug: true,
            child: Padding(
              padding: EdgeInsets.symmetric(
                horizontal: 18,
                vertical: 19 - 9 * small,
              ),
              child: Row(
                children: [
                  Expanded(
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          choice.text,
                          maxLines: small > .5 ? 1 : 3,
                          overflow: TextOverflow.ellipsis,
                          style: type(
                            17 - 2 * small,
                            weight: FontWeight.w600,
                            color: paperInk,
                            tracking: -.4,
                            height: 1.18,
                          ),
                        ),
                        if (moved && small < .5)
                          Padding(
                            padding: const EdgeInsets.only(top: 2),
                            child: Text(
                              'You put it ${_nth[was]}',
                              style: type(
                                15,
                                color: paperInk.withValues(alpha: .66),
                                tracking: -.2,
                              ),
                            ),
                          ),
                      ],
                    ),
                  ),
                  if (named)
                    Opacity(
                      opacity: sorted.value.clamp(0, 1),
                      child: Padding(
                        padding: const EdgeInsets.only(left: 12),
                        child: Text(
                          '${choice.chapter}',
                          style: type(
                            26 - 8 * small,
                            weight: FontWeight.w700,
                            color: paperInk,
                            tracking: -1,
                            height: 1,
                          ),
                        ),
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
    final plan = _plan();
    return ListenableBuilder(
      listenable: Listenable.merge([
        stage,
        enter,
        sorted,
        out,
        lit,
        ...spots.values,
      ]),
      builder: (context, _) {
        final t = out.value, eased = t.clamp(0.0, 1.0);
        final right =
            checked &&
            [
              for (var i = 0; i < given.length; i++)
                given[i] == widget.answer[i],
            ].every((same) => same);
        Widget placed(TestChoice c) {
          final i = widget.question.choices.indexWhere((o) => o.id == c.id);
          final at = order.indexWhere((o) => o.id == c.id);
          final come = (enter.value * 1.6 - i * .2).clamp(0.0, 1.0);
          final centre = _line(spots[c.id]!.value);
          final goal = rowTop + row * (at + .5);
          return Positioned(
            key: ValueKey(c.id),
            left: 22 - 2 * eased + (1 - come) * size.width,
            width: size.width - 44 + 4 * eased,
            top: centre + (goal - centre) * t - 60,
            height: 120,
            child: Center(
              child: Transform.rotate(
                angle:
                    const [-.012, .009, -.006, .013][i % 4] *
                    (held == c.id ? 0 : 1 - eased),
                child: _slip(c, eased),
              ),
            ),
          );
        }

        return Stack(
          fit: StackFit.expand,
          children: [
            if (leaving)
              Positioned(
                left: plan.left,
                top: plan.top + (1 - t) * 190,
                width: plan.width,
                child: Transform(
                  alignment: Alignment.bottomCenter,
                  transform: Matrix4.identity()
                    ..setEntry(3, 2, -1 / 1300)
                    ..rotateX(
                      1.45 * (1 - Curves.easeOutCubic.transform(eased)),
                    ),
                  child: PaperPage(
                    plan,
                    folio: 'Chapter ${q.chapter}',
                    child: LitPassage(q.passage, lit: q.lit, shown: lit.value),
                  ),
                ),
              ),
            BookLayer(stage, BookPart.behind),
            BookLayer(stage, BookPart.front),
            for (final c in widget.question.choices)
              if (c.id != held) placed(c),
            for (final c in widget.question.choices)
              if (c.id == held) placed(c),
            Positioned(
              left: 28,
              right: 28,
              top: checked ? 120 : 124,
              child: checked
                  ? Opacity(
                      opacity: sorted.value.clamp(0, 1),
                      child: Verdict(right: right, also: ''),
                    )
                  : Opacity(
                      opacity: enter.value.clamp(0, 1),
                      child: Asked(q, large: 34),
                    ),
            ),
            if (!checked)
              Positioned(
                left: 0,
                right: 0,
                bottom: 44,
                child: Center(
                  child: StageButton(
                    'Done',
                    () => unawaited(_check()),
                    strong: true,
                  ),
                ),
              ),
          ],
        );
      },
    );
  }
}
