import 'dart:math' as math;
import 'dart:ui' show lerpDouble;

import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../../domain/notebook_visuals/note_source.dart';
import '../../../domain/notebook_visuals/same_items.dart';
import '../../../domain/notebook_visuals/tidying.dart';
import '../../../domain/notebook_visuals/told.dart';
import '../../cover_tint.dart';
import '../../haptics.dart';
import '../../press.dart';
import 'copy.dart';
import 'line_glyph.dart';
import 'look.dart';
import 'moving_stage.dart';

class TidyStage extends StatefulWidget {
  const TidyStage({
    required this.scraps,
    required this.notes,
    required this.tidied,
    required this.tint,
    required this.copy,
    this.watched = true,
    this.light,
    this.openNote,
    this.openScrap,
    this.onSettled,
    super.key,
  });
  final List<Scrap> scraps;
  final List<TidiedNote> notes;
  final bool tidied, watched;
  final CoverTint tint;
  final NotebookCopy copy;
  final Offset? light;
  final ValueChanged<TidiedNote>? openNote;
  final ValueChanged<Scrap>? openScrap;
  final VoidCallback? onSettled;

  @override
  State<TidyStage> createState() => _TidyStageState();
}

class _TidyStageState extends State<TidyStage>
    with SingleTickerProviderStateMixin {
  late final AnimationController clock;
  late TidyCast cast;
  late _TidyPlan plan;

  @override
  void initState() {
    super.initState();
    clock = AnimationController(vsync: this, value: widget.tidied ? 1 : 0)
      ..addStatusListener(_settled);
    _cast();
  }

  void _cast() {
    cast = TidyCast.of(widget.scraps, widget.notes);
    plan = _TidyPlan(clock, cast, widget.notes.length)
      ..tidied = widget.tidied
      ..light = widget.light;
  }

  void _settled(AnimationStatus status) {
    if (status.isAnimating) return;
    plan.rest();
    widget.onSettled?.call();
  }

  @override
  void didUpdateWidget(TidyStage old) {
    super.didUpdateWidget(old);
    if (!sameItems(old.scraps, widget.scraps) ||
        !sameItems(old.notes, widget.notes)) {
      plan.dispose();
      _cast();
      clock.value = widget.tidied ? 1 : 0;
      return;
    }
    plan.light = widget.light;
    if (old.tidied != widget.tidied) _play();
  }

  void _play() {
    final still = MediaQuery.disableAnimationsOf(context);
    plan
      ..tidied = widget.tidied
      ..quiet = still || !widget.watched;
    final whole = plan.quiet ? .3 : plan.score.length;
    Duration lasting(double seconds) =>
        Duration(microseconds: (seconds * 1e6).round());
    if (!widget.watched) {
      clock.value = widget.tidied ? 1 : 0;
      plan.rest();
      return;
    }
    if (widget.tidied) {
      clock.animateTo(1, duration: lasting(whole * (1 - clock.value)));
    } else {
      Haptics.press();
      clock.animateBack(
        0,
        duration: lasting(whole * (plan.quiet ? 1 : .5) * clock.value),
      );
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
    final copy = widget.copy;
    plan
      ..look = look
      ..rtl = Directionality.of(context) == TextDirection.rtl;
    return MovingStage(
      plan: plan,
      children: [
        for (final (i, child) in [
          _Heading(
            copy.keptWhileReading,
            copy.scraps(widget.scraps.length),
            look,
          ),
          _Heading(
            copy.tidied,
            copy.tidiedInto(countTidied(widget.notes, widget.scraps.length)),
            look,
          ),
          for (final scrap in cast.scraps)
            ScrapCard(
              scrap,
              look: look,
              copy: copy,
              open: widget.openScrap == null
                  ? null
                  : () => widget.openScrap!(scrap),
            ),
          if (cast.waiting > 0)
            _Paper(
              look: look,
              child: Text(copy.moreScraps(cast.waiting), style: look.detail),
            ),
          for (final note in widget.notes)
            TidiedCard(
              note,
              look: look,
              copy: copy,
              open: widget.openNote == null
                  ? null
                  : () => widget.openNote!(note),
            ),
        ].indexed)
          Semantics(
            container: true,
            sortKey: OrdinalSortKey(i.toDouble()),
            child: RepaintBoundary(child: child),
          ),
      ],
    );
  }
}

double _part(double t, double from, double lasting) =>
    ((t - from) / lasting).clamp(0.0, 1.0);

class _TidyPlan extends StagePlan {
  _TidyPlan(this.clock, this.cast, this.notes)
    : score = TidyScore.of(cast, notes),
      loose = cast.scraps.length + (cast.waiting > 0 ? 1 : 0) {
    clock.addListener(notifyListeners);
  }
  final AnimationController clock;
  final TidyCast cast;
  final int notes, loose;
  final TidyScore score;
  late NotebookLook look;
  bool tidied = false, quiet = false, rtl = false;
  Offset? light;

  static const _tilts = [-1.4, 1.1, -.8, 1.3, -1.0, .9, -1.2];
  static const _gap = 11.0, _under = 20.0;
  double _width = 0, _oldTop = 0, _newTop = 0;
  List<Size> _sizes = const [];
  List<double> _noteTops = const [];
  final _stages = <List<double>>[];

  int get _firstScrap => 2;
  int get _firstNote => 2 + loose;
  double get _now => clock.value * score.length;
  bool get _quietly => quiet;

  int _groupOf(int scrap) => scrap < cast.groups.length
      ? cast.groups[scrap]
      : math.max(0, score.acts.length - 1);

  void rest() => notifyListeners();

  @override
  void dispose() {
    clock.removeListener(notifyListeners);
    super.dispose();
  }

  @override
  bool get moving => clock.isAnimating;

  @override
  bool present(int child) => switch (child) {
    0 => !tidied,
    1 => tidied,
    _ when child < _firstNote => !tidied,
    _ => tidied,
  };

  @override
  BoxConstraints room(int child, double width) =>
      child >= _firstScrap && child < _firstNote
      ? BoxConstraints(maxWidth: width * .88)
      : BoxConstraints.tightFor(width: width);

  @override
  void arrange(double width, List<Size> sizes) {
    _width = width;
    _sizes = sizes;
    _oldTop = sizes[0].height + _under;
    _newTop = sizes[1].height + _under;
    var y = 0.0;
    _noteTops = [
      for (var i = 0; i < notes; i++)
        (y += sizes[_firstNote + i].height + _gap),
    ];
    _noteTops = [0, ..._noteTops];
    _stages.clear();
    for (var stage = 0; stage <= score.acts.length; stage++) {
      var at = stage == 0 ? 0.0 : _noteTops[stage];
      _stages.add([
        for (var i = 0; i < loose; i++)
          if (_groupOf(i) < stage)
            at
          else
            (at += sizes[_firstScrap + i].height + 9) -
                sizes[_firstScrap + i].height -
                9,
      ]);
    }
  }

  double get _swap {
    if (_quietly) return clock.value < .5 ? 0 : 1;
    if (score.acts.isEmpty) return clock.value;
    return _part(_now, score.acts.last.rise + .2, .62);
  }

  double get _heapTall =>
      _oldTop +
      (loose == 0 ? 0 : _stages.first.last + _sizes[_firstNote - 1].height);
  double get _notesTall => _newTop + _noteTops.last - (notes == 0 ? 0 : _gap);

  @override
  double get height => lerpDouble(
    _heapTall,
    _notesTall,
    Curves.easeInOutCubic.transform(_swap),
  )!;

  double get _top =>
      lerpDouble(_oldTop, _newTop, Curves.easeInOutCubic.transform(_swap))!;

  double _left(int scrap) {
    final room = _width - _sizes[_firstScrap + scrap].width;
    return scrap.isOdd != rtl ? room : 0;
  }

  Offset _centre(int act) {
    final size = _sizes[_firstNote + act];
    return Offset(_width / 2, _top + _noteTops[act] + size.height / 2);
  }

  Pose _flat(double x, double y, double alpha) =>
      (at: Offset(x, y), scale: 1, turn: 0, alpha: alpha);

  @override
  Pose? pose(int child) {
    if (child < 0 || _sizes.length <= child) return null;
    final turned = _swap;
    if (child < 2) {
      final old = child == 0;
      final alpha = _quietly
          ? _quietAlpha(old: old)
          : old
          ? 1 - turned * 2.4
          : turned * 1.9 - .9;
      return _flat(
        0,
        _quietly ? 0 : (old ? -8 * turned : 10 * (1 - turned)),
        alpha.clamp(0, 1),
      );
    }
    return child < _firstNote
        ? _scrap(child - _firstScrap)
        : _note(child - _firstNote);
  }

  double _quietAlpha({required bool old}) => old
      ? (1 - clock.value * 2).clamp(0, 1)
      : (clock.value * 2 - 1).clamp(0, 1);

  Pose? _scrap(int scrap) {
    final size = _sizes[_firstScrap + scrap];
    final tilt = _tilts[scrap % _tilts.length] * math.pi / 180;
    final home = Offset(_left(scrap), _oldTop + _stages.first[scrap]);
    if (_quietly || score.acts.isEmpty) {
      return (at: home, scale: 1, turn: tilt, alpha: _quietAlpha(old: true));
    }
    final now = _now, group = _groupOf(scrap), own = score.acts[group];
    var y = home.dy;
    for (var stage = 0; stage < group; stage++) {
      final act = score.acts[stage];
      final moved = NotebookLook.travel.transform(
        _part(now, act.start + .12, act.rise - act.start + .26),
      );
      y += (_stages[stage + 1][scrap] - _stages[stage][scrap]) * moved;
    }
    final order = own.scraps.indexOf(scrap);
    final flown = _part(now, own.start + order * TidyScore.gap, TidyScore.fly);
    if (flown >= 1) return null;
    final eased = NotebookLook.travel.transform(flown);
    final dimmed =
        _part(now, score.acts.first.start, .4) *
        (1 - _part(now, own.start - .1, .24));
    final from = Offset(home.dx, y) + size.center(Offset.zero);
    final centre = Offset.lerp(from, _centre(group), eased)!;
    final lift = math.sin(eased * math.pi) * -16;
    final side = scrap.isOdd ? 1 : -1;
    return (
      at: centre - size.center(Offset.zero) + Offset(side * lift * .7, lift),
      scale: 1 - .62 * eased + .03 * math.sin(flown * math.pi),
      turn: tilt * (1 - eased) + side * .05 * math.sin(eased * math.pi),
      alpha: (1 - .6 * dimmed) * (1 - _part(eased, .52, .46)),
    );
  }

  Pose? _note(int note) {
    final y = _noteTops[note];
    if (_quietly) return _flat(0, _newTop + y, _quietAlpha(old: false));
    if (score.acts.isEmpty) return _flat(0, _top + y, clock.value);
    final act = math.min(note, score.acts.length - 1);
    final rise = score.acts[act].rise + (note - act) * TidyScore.lag;
    final raw = _part(_now, rise, TidyScore.rise);
    if (raw <= 0) return null;
    final v = NotebookLook.settle.transform(raw);
    return (
      at: Offset(0, _top + y + (1 - v) * 34),
      scale: .95 + .05 * v,
      turn: 0,
      alpha: (raw * 3.2).clamp(0, 1),
    );
  }

  @override
  void under(Canvas canvas, Offset Function(Offset) toLocal) {
    if (!moving || _quietly) return;
    for (final (i, act) in score.acts.indexed) {
      final through = _part(_now, act.start + .1, act.rise - act.start + .5);
      if (through <= 0 || through >= 1) continue;
      _glow(canvas, _centre(i), 90 + 90 * through, math.sin(through * math.pi));
    }
  }

  @override
  void prepare(Canvas canvas) {
    _glow(canvas, Offset(_width / 2, 90), 90, .012);
    canvas.drawCircle(
      Offset(_width / 2, 90),
      2,
      Paint()..color = look.hot.withValues(alpha: .01),
    );
  }

  void _glow(Canvas canvas, Offset centre, double reach, double strength) {
    final color = look.hot;
    canvas.drawCircle(
      centre,
      reach,
      Paint()
        ..shader = RadialGradient(
          colors: [
            color.withValues(alpha: .42 * strength),
            color.withValues(alpha: .12 * strength),
            color.withValues(alpha: 0),
          ],
          stops: const [0, .45, 1],
        ).createShader(Rect.fromCircle(center: centre, radius: reach)),
    );
  }

  @override
  void over(Canvas canvas, Offset Function(Offset) toLocal) {
    final source = light;
    if (source == null || !moving || _quietly || score.acts.isEmpty) return;
    final from = toLocal(source);
    final begin = score.acts.first.start, end = score.acts.last.rise;
    const life = .8;
    final count = ((end - begin) * 64).ceil();
    final paint = Paint();
    for (var i = 0; i < count; i++) {
      final born = begin + (end - begin) * i / count;
      final age = (_now - born) / life;
      if (age <= 0 || age >= 1) continue;
      var act = 0;
      while (act + 1 < score.acts.length &&
          born > score.acts[act + 1].start - .2) {
        act++;
      }
      final to = _centre(act);
      final along = Curves.easeInOut.transform(age);
      final off = to - from;
      final side = Offset(-off.dy, off.dx) / math.max(1, off.distance);
      final sway =
          math.sin(i * 2.399) * 17 * math.sin(age * math.pi) +
          math.sin(along * math.pi) * 22;
      paint.color = look.hot.withValues(alpha: math.sin(age * math.pi) * .9);
      canvas.drawCircle(
        from + off * along + side * sway,
        1 + (i % 4) * .4,
        paint,
      );
    }
  }
}

class _Heading extends StatelessWidget {
  const _Heading(this.title, this.under, this.look);
  final String title, under;
  final NotebookLook look;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Semantics(header: true, child: Text(title, style: look.title)),
      const SizedBox(height: 6),
      Text(under, style: look.detail),
    ],
  );
}

class _Paper extends StatelessWidget {
  const _Paper({required this.look, required this.child});
  final NotebookLook look;
  final Widget child;

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: look.card(radius: 20),
    child: Padding(
      padding: const EdgeInsets.fromLTRB(16, 12, 16, 13),
      child: child,
    ),
  );
}

class ScrapCard extends StatelessWidget {
  const ScrapCard(
    this.scrap, {
    required this.look,
    required this.copy,
    this.open,
    super.key,
  });
  final Scrap scrap;
  final NotebookLook look;
  final NotebookCopy copy;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final quoted = scrap.source.origin == NoteOrigin.highlighted;
    final from = copy.source(scrap.source);
    final card = _Paper(
      look: look,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            scrap.words,
            maxLines: 5,
            overflow: TextOverflow.ellipsis,
            style: quoted
                ? look.spoken(20)
                : look.line.copyWith(fontSize: 16, height: 1.36),
          ),
          const SizedBox(height: 2),
          Text(from, style: look.small),
        ],
      ),
    );
    return open == null
        ? MergeSemantics(child: card)
        : Press(
            told([scrap.words, from]),
            open!,
            card,
            radius: 20,
            grow: false,
          );
  }
}

class TidiedCard extends StatelessWidget {
  const TidiedCard(
    this.note, {
    required this.look,
    required this.copy,
    this.open,
    super.key,
  });
  final TidiedNote note;
  final NotebookLook look;
  final NotebookCopy copy;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final kind =
        note.about ??
        switch (note.kind) {
          TidiedKind.idea => copy.idea,
          TidiedKind.person => copy.person,
          TidiedKind.question => copy.question,
        };
    final linked = note.linkedTo;
    final under = switch (note.kind) {
      TidiedKind.question => copy.waiting,
      _ when linked != null =>
        '${copy.keptFrom(note.from.length)}. ${copy.linkedTo(linked)}',
      TidiedKind.person => copy.filedWithPeople,
      TidiedKind.idea => copy.keptFrom(note.from.length),
    };
    final card = DecoratedBox(
      decoration: switch (note.kind) {
        TidiedKind.idea => look.tinted(look.secondOrb),
        TidiedKind.person => look.tinted(NotebookLook.pearl, strength: .35),
        TidiedKind.question => look.tinted(look.firstOrb),
      },
      child: Padding(
        padding: const EdgeInsets.fromLTRB(18, 15, 18, 16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(kind, style: look.onTint),
            const SizedBox(height: 3),
            Text(note.title, style: look.spoken(24)),
            const SizedBox(height: 8),
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                LineGlyph(
                  switch (note.kind) {
                    TidiedKind.question => Icons.schedule,
                    TidiedKind.person => Icons.person_outline,
                    TidiedKind.idea => Icons.link,
                  },
                  beside: look.onTint,
                  size: 17,
                  gap: 8,
                  color: look.first,
                ),
                Expanded(child: Text(under, style: look.onTint)),
              ],
            ),
          ],
        ),
      ),
    );
    return open == null
        ? MergeSemantics(child: card)
        : Press(
            told([kind, note.title, under]),
            open!,
            card,
            radius: 24,
            grow: false,
          );
  }
}

enum TidiedState { done, undoing, putBack }

class TidiedLine extends StatelessWidget {
  const TidiedLine({
    required this.count,
    required this.state,
    required this.tint,
    required this.copy,
    required this.undo,
    this.leftAlone = 0,
    this.open,
    super.key,
  });
  final TidyCount count;
  final TidiedState state;
  final int leftAlone;
  final CoverTint tint;
  final NotebookCopy copy;
  final VoidCallback undo;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final look = NotebookLook.of(context, tint);
    final still = MediaQuery.disableAnimationsOf(context);
    final told = switch (state) {
      TidiedState.done => copy.tidiedInto(count),
      TidiedState.undoing => copy.undoing,
      TidiedState.putBack =>
        leftAlone == 0 ? copy.putBack : copy.leftAlone(leftAlone),
    };
    final words = Padding(
      padding: const EdgeInsets.symmetric(vertical: 14),
      child: Text(told, style: look.line.copyWith(fontSize: 16, height: 1.36)),
    );
    return DecoratedBox(
      decoration: look.card(),
      child: Padding(
        padding: const EdgeInsetsDirectional.only(start: 18, end: 8),
        child: AnimatedSize(
          duration: Duration(milliseconds: still ? 0 : 320),
          curve: NotebookLook.settle,
          alignment: AlignmentDirectional.topStart,
          child: AnimatedSwitcher(
            duration: Duration(milliseconds: still ? 120 : 260),
            layoutBuilder: (now, before) => Stack(
              children: [
                for (final old in before)
                  Positioned(left: 0, right: 0, top: 0, child: old),
                ?now,
              ],
            ),
            child: Row(
              key: ValueKey((state, told)),
              children: [
                Expanded(
                  child: Semantics(
                    liveRegion: state != TidiedState.done,
                    child: open == null || state != TidiedState.done
                        ? words
                        : Press(told, open!, words, radius: 14, grow: false),
                  ),
                ),
                if (state == TidiedState.done)
                  Press(
                    copy.undo,
                    undo,
                    ConstrainedBox(
                      constraints: const BoxConstraints(
                        minWidth: 48,
                        minHeight: 48,
                      ),
                      child: Center(
                        widthFactor: 1,
                        child: Padding(
                          padding: const EdgeInsets.symmetric(horizontal: 12),
                          child: Text(
                            copy.undo,
                            style: look.strong.copyWith(color: look.first),
                          ),
                        ),
                      ),
                    ),
                    grow: false,
                  )
                else
                  const SizedBox(width: 10, height: 48),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
