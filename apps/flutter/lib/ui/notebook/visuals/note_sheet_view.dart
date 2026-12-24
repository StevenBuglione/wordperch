import 'dart:math' as math;

import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../../domain/notebook_visuals/note_sheet.dart';
import '../../cover_tint.dart';
import '../../reader_segments.dart';
import 'copy.dart';
import 'look.dart';
import 'moving_stage.dart';

class SheetLayoutPicker extends StatelessWidget {
  const SheetLayoutPicker({
    required this.layout,
    required this.choose,
    required this.copy,
    super.key,
  });
  final SheetLayout layout;
  final ValueChanged<SheetLayout> choose;
  final NotebookCopy copy;

  @override
  Widget build(BuildContext context) => Semantics(
    container: true,
    label: copy.layouts,
    explicitChildNodes: true,
    child: ReaderSegments(
      values: {
        SheetLayout.kept: copy.layoutKept,
        SheetLayout.questions: copy.layoutQuestions,
        SheetLayout.cards: copy.layoutCards,
      },
      selected: layout,
      choose: choose,
    ),
  );
}

class NoteSheetView extends StatefulWidget {
  const NoteSheetView({
    required this.note,
    required this.layout,
    required this.tint,
    required this.copy,
    this.onSettled,
    super.key,
  });
  final SheetNote note;
  final SheetLayout layout;
  final CoverTint tint;
  final NotebookCopy copy;
  final VoidCallback? onSettled;

  @override
  State<NoteSheetView> createState() => _NoteSheetViewState();
}

class _NoteSheetViewState extends State<NoteSheetView>
    with SingleTickerProviderStateMixin {
  late final AnimationController clock;
  late _SheetPlan plan;

  @override
  void initState() {
    super.initState();
    clock = AnimationController(vsync: this, value: 1)
      ..addStatusListener((status) {
        if (!status.isCompleted) return;
        plan.rest();
        widget.onSettled?.call();
      });
    plan = _SheetPlan(clock, widget.note, widget.layout);
  }

  @override
  void didUpdateWidget(NoteSheetView old) {
    super.didUpdateWidget(old);
    if (old.note != widget.note) {
      plan.dispose();
      clock.value = 1;
      plan = _SheetPlan(clock, widget.note, widget.layout);
    } else if (old.layout != widget.layout) {
      final still = MediaQuery.disableAnimationsOf(context);
      plan.turnTo(widget.layout, still: still);
      final items = widget.note.points.length + 1;
      clock
        ..duration = still
            ? const Duration(milliseconds: 220)
            : Duration(milliseconds: (_SheetPlan.span(items) * 1000).round())
        ..forward(from: 0);
    }
  }

  @override
  void dispose() {
    plan.dispose();
    clock.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final look = NotebookLook.of(context, widget.tint);
    final note = widget.note, short = note.short;
    final roomy = MediaQuery.textScalerOf(context).scale(16) <= 21;
    plan
      ..look = look
      ..roomy = roomy
      ..rtl = Directionality.of(context) == TextDirection.rtl;
    final asked = look.strong.copyWith(fontSize: 15, color: look.first);
    final told = look.line.copyWith(fontSize: 15, height: 1.4);
    return MovingStage(
      plan: plan,
      children: [
        for (final (i, child) in [
          Semantics(
            header: true,
            child: Text(note.title, style: look.spoken(26)),
          ),
          if (short == null)
            const SizedBox.shrink()
          else
            Text.rich(
              TextSpan(
                children: [
                  TextSpan(
                    text: '${widget.copy.inShort} ',
                    style: look.strong.copyWith(fontSize: 15),
                  ),
                  TextSpan(text: short),
                ],
              ),
              style: told,
            ),
          for (final point in note.points) ...[
            Text(point.words, style: look.line),
            Text(point.words, style: told),
            MergeSemantics(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  if (point.heading case final heading?)
                    Padding(
                      padding: const EdgeInsets.only(bottom: 5),
                      child: Text(
                        heading,
                        style: look.strong.copyWith(height: 1.24),
                      ),
                    ),
                  Text(point.words, style: told),
                  if (point.question case final question?)
                    Padding(
                      padding: const EdgeInsets.only(top: 9),
                      child: Text(
                        question,
                        style: look.small.copyWith(color: look.first),
                      ),
                    ),
                ],
              ),
            ),
            if (point.question case final question?) ...[
              Text(question, style: asked),
              Text(question, style: asked),
            ] else ...[
              const SizedBox.shrink(),
              const SizedBox.shrink(),
            ],
          ],
        ].indexed)
          Semantics(
            container: true,
            sortKey: OrdinalSortKey(plan.turnOf(i)),
            child: RepaintBoundary(child: child),
          ),
      ],
    );
  }
}

class _Mix {
  const _Mix(this.kept, this.questions, this.cards);
  _Mix.only(SheetLayout layout)
    : kept = layout == SheetLayout.kept ? 1 : 0,
      questions = layout == SheetLayout.questions ? 1 : 0,
      cards = layout == SheetLayout.cards ? 1 : 0;
  final double kept, questions, cards;

  static _Mix between(_Mix a, _Mix b, double t) => _Mix(
    a.kept + (b.kept - a.kept) * t,
    a.questions + (b.questions - a.questions) * t,
    a.cards + (b.cards - a.cards) * t,
  );
  double number(double a, double b, double c) =>
      a * kept + b * questions + c * cards;
  Rect rect(Rect a, Rect b, Rect c) => Rect.fromLTRB(
    number(a.left, b.left, c.left),
    number(a.top, b.top, c.top),
    number(a.right, b.right, c.right),
    number(a.bottom, b.bottom, c.bottom),
  );
}

double _shown(double part) => (part * 2 - 1).clamp(0.0, 1.0);

class _SheetPlan extends StagePlan {
  _SheetPlan(this.clock, this.note, this.layout)
    : _from = List.filled(note.points.length + 1, _Mix.only(layout)) {
    clock.addListener(notifyListeners);
  }
  final AnimationController clock;
  final SheetNote note;
  SheetLayout layout;
  late NotebookLook look;
  bool roomy = true, rtl = false, _still = false;
  List<_Mix> _from;

  static const _each = 5, _lead = 2;
  static const _pad = EdgeInsets.fromLTRB(16, 12, 16, 13);
  static double span(int items) =>
      .8 + math.min(.3, math.max(0, items - 1) * .045);

  double _width = 0;
  List<Size> _sizes = const [];
  final _box = <List<Rect>>[];
  final _asks = <(Offset, Offset)>[];
  List<Rect> _short = const [];
  List<double> _tall = const [0, 0, 0];

  int get _count => note.points.length;
  bool get _beside => roomy;
  bool _alone(int point) => _count.isOdd && point == _count - 1;
  bool get _paired => roomy && _count > 1;

  void rest() => notifyListeners();

  void turnTo(SheetLayout next, {required bool still}) {
    _from = still
        ? List.filled(_count + 1, _Mix.only(layout))
        : [for (var i = 0; i <= _count; i++) _mix(i)];
    _still = still;
    layout = next;
  }

  @override
  void dispose() {
    clock.removeListener(notifyListeners);
    super.dispose();
  }

  @override
  bool get moving => clock.isAnimating;

  _Mix _mix(int item) {
    final goal = _Mix.only(layout);
    if (clock.value >= 1) return goal;
    if (_still) return clock.value < .5 ? _from[item] : goal;
    final items = _count + 1;
    final delay = math.min(.3 / math.max(1, items - 1), .045) * item;
    final raw = ((clock.value * span(items) - delay) / .8).clamp(0.0, 1.0);
    return _Mix.between(
      _from[item],
      goal,
      const Cubic(.3, .9, .25, 1).transform(raw),
    );
  }

  double get _fade =>
      _still && moving ? (clock.value * 2 - 1).abs().clamp(0.0, 1.0) : 1;

  double get _askWide => 112;
  double get _half => (_width - 10) / 2;

  @override
  BoxConstraints room(int child, double width) {
    _width = width;
    final inside = _pad.horizontal;
    BoxConstraints tight(double wide) =>
        BoxConstraints.tightFor(width: math.max(0, wide));
    if (child == 0) return tight(width);
    if (child == 1) return tight(width - inside);
    return tight(switch ((child - _lead) % _each) {
      0 => width,
      1 => (_beside ? width - _askWide - 12 : width) - inside,
      2 =>
        (_paired && !_alone((child - _lead) ~/ _each) ? _half : width) - inside,
      3 => width,
      _ => _beside ? _askWide : width,
    });
  }

  @override
  void arrange(double width, List<Size> sizes) {
    _width = width;
    _sizes = sizes;
    Size at(int point, int kind) => sizes[_lead + point * _each + kind];
    Rect boxed(double x, double y, double wide, double tall) =>
        Rect.fromLTWH(rtl ? width - x - wide : x, y, wide, tall);
    _box.clear();
    _asks.clear();
    final top = sizes[0].height + 14;
    final brief = note.short == null ? 0.0 : sizes[1].height + _pad.vertical;
    final after = brief == 0 ? 0.0 : brief + 14;

    var y = top + after;
    final kept = <Rect>[], keptAsks = <double>[];
    for (var i = 0; i < _count; i++) {
      kept.add(boxed(0, y, width, at(i, 0).height));
      y += at(i, 0).height + 13;
    }
    for (var i = 0; i < _count; i++) {
      keptAsks.add(y + 3);
      final tall = at(i, 3).height;
      if (tall > 0) y += tall + 8;
    }
    final keptTall = y;

    y = top;
    final beside = <Rect>[], besideAsks = <Offset>[];
    for (var i = 0; i < _count; i++) {
      final ask = at(i, 4).height, words = at(i, 1).height + _pad.vertical;
      if (_beside) {
        besideAsks.add(Offset(rtl ? width - _askWide : 0, y + _pad.top));
        beside.add(boxed(_askWide + 12, y, width - _askWide - 12, words));
        y += math.max(ask + _pad.top, words) + 9;
      } else {
        besideAsks.add(Offset(0, y));
        if (ask > 0) y += ask + 6;
        beside.add(boxed(0, y, width, words));
        y += words + 16;
      }
    }
    final besideShort = y + 1;
    final besideTall = y + (brief == 0 ? 0 : brief + 10);

    y = top + after;
    final cards = <Rect>[];
    for (var i = 0; i < _count; i += _paired ? 2 : 1) {
      final here = at(i, 2).height + _pad.vertical;
      if (!_paired || i + 1 >= _count) {
        cards.add(boxed(0, y, width, here));
        y += cards.last.height + 10;
        continue;
      }
      final tall = math.max(here, at(i + 1, 2).height + _pad.vertical);
      cards
        ..add(boxed(0, y, _half, tall))
        ..add(boxed(_half + 10, y, _half, tall));
      y += tall + 10;
    }
    for (var i = 0; i < _count; i++) {
      _box.add([kept[i], beside[i], cards[i]]);
      _asks.add((Offset(0, keptAsks[i]), besideAsks[i]));
    }
    _short = [
      boxed(0, top, width, brief),
      boxed(0, besideShort, width, brief),
      boxed(0, top, width, brief),
    ];
    _tall = [keptTall, besideTall, y];
  }

  @override
  double get height => _mix(_count ~/ 2).number(_tall[0], _tall[1], _tall[2]);

  (Rect, double) get _brief {
    final first = _mix(0).questions, last = _mix(_count).questions;
    final top = _shown(1 - math.max(first, last));
    final under = _shown(math.min(first, last));
    final seen = math.max(top, under);
    return (_short[under > top ? 1 : 0].translate(0, 10 * (1 - seen)), seen);
  }

  Offset _inside(Offset at, int child) =>
      Offset(at.dx.clamp(0, math.max(0, _width - _sizes[child].width)), at.dy);

  Pose _flat(Offset at, double alpha) =>
      (at: at, scale: 1, turn: 0, alpha: alpha * _fade);

  double turnOf(int child) {
    if (child == 0) return -2;
    if (child == 1) return layout == SheetLayout.questions ? 1e6 : -1;
    final point = (child - _lead) ~/ _each;
    return switch ((child - _lead) % _each) {
      3 => 1e5 + point,
      4 => point * 2,
      _ => point * 2 + 1,
    }.toDouble();
  }

  @override
  bool present(int child) {
    if (child < _lead) return child == 0 || note.short != null;
    final kind = (child - _lead) % _each;
    final asks = note.points[(child - _lead) ~/ _each].question != null;
    return switch (layout) {
      SheetLayout.kept => kind == 0 || kind == 3 && asks,
      SheetLayout.questions => kind == 1 || kind == 4 && asks,
      SheetLayout.cards => kind == 2,
    };
  }

  @override
  Pose? pose(int child) {
    if (child < 0 || child >= _sizes.length) return null;
    if (child == 0) return (at: Offset.zero, scale: 1, turn: 0, alpha: 1);
    if (child == 1) {
      if (note.short == null) return null;
      final (box, seen) = _brief;
      return _flat(box.topLeft + _pad.topLeft, seen);
    }
    final point = (child - _lead) ~/ _each, kind = (child - _lead) % _each;
    final mix = _mix(point), rects = _box[point];
    final box = mix.rect(rects[0], rects[1], rects[2]);
    final (keptAsk, besideAsk) = _asks[point];
    final words = _inside(
      box.topLeft + _pad.topLeft * (kind == 0 ? 1 - mix.kept : 1),
      child,
    );
    Offset near(Offset at, double part) => at + Offset(0, 10 * (1 - part));
    return switch (kind) {
      0 => _flat(words, _shown(mix.kept)),
      1 => _flat(words, _shown(mix.questions)),
      2 => _flat(words, _shown(mix.cards)),
      3 => _flat(near(keptAsk, mix.kept), _shown(mix.kept)),
      _ => _flat(near(besideAsk, mix.questions), _shown(mix.questions)),
    };
  }

  @override
  void under(Canvas canvas, Offset Function(Offset) toLocal) {
    final fill = Paint(), line = Paint()..style = PaintingStyle.stroke;
    void card(Rect box, double strength, double radius) {
      if (strength <= .01 || box.isEmpty) return;
      final shape = RRect.fromRectAndRadius(box, Radius.circular(radius));
      canvas
        ..drawRRect(
          shape,
          fill
            ..color = look.surface.withValues(alpha: look.surface.a * strength),
        )
        ..drawRRect(
          shape.deflate(.5),
          line..color = look.edge.withValues(alpha: look.edge.a * strength),
        );
    }

    if (note.short != null) {
      final (box, seen) = _brief;
      card(box, seen * _fade, 16);
    }
    for (var i = 0; i < _count; i++) {
      final mix = _mix(i), rects = _box[i];
      card(
        mix.rect(rects[0], rects[1], rects[2]),
        (1 - mix.kept) * _fade,
        16 + 4 * mix.cards,
      );
    }
  }
}
