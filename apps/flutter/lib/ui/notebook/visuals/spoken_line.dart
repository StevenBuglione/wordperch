import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import '../../../domain/notebook_visuals/spoken_words.dart';
import '../../cover_tint.dart';
import '../../haptics.dart';
import 'look.dart';

@immutable
class WordsArrival {
  const WordsArrival({
    required this.said,
    required this.from,
    required this.style,
    this.align = TextAlign.start,
    this.light,
    this.floor,
  });
  final String said;
  final Rect from;
  final TextStyle style;
  final TextAlign align;
  final Offset? light;
  final double? floor;

  double get rise =>
      floor == null ? 0 : math.max<double>(0, from.bottom - floor!);
}

class SpokenLine extends StatefulWidget {
  const SpokenLine(
    this.words, {
    required this.tint,
    this.arrival,
    this.style,
    this.strut,
    this.onSettled,
    super.key,
  });
  final String words;
  final CoverTint tint;
  final WordsArrival? arrival;
  final TextStyle? style;
  final StrutStyle? strut;
  final VoidCallback? onSettled;

  @override
  State<SpokenLine> createState() => _SpokenLineState();
}

class _SpokenLineState extends State<SpokenLine>
    with SingleTickerProviderStateMixin {
  late final AnimationController clock;
  final portal = OverlayPortalController();
  final box = GlobalKey();
  _Flight? flight;
  bool begun = false;

  @override
  void initState() {
    super.initState();
    clock = AnimationController(
      vsync: this,
      value: widget.arrival == null ? 1 : 0,
    )..addStatusListener(_settled);
  }

  void _settled(AnimationStatus status) {
    if (!status.isCompleted) return;
    portal.hide();
    final done = flight;
    setState(() => flight = null);
    WidgetsBinding.instance.addPostFrameCallback((_) => done?.dispose());
    Haptics.press();
    widget.onSettled?.call();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final arrival = widget.arrival;
    if (begun || arrival == null) return;
    begun = true;
    if (MediaQuery.disableAnimationsOf(context)) {
      clock
        ..duration = const Duration(milliseconds: 240)
        ..forward();
      return;
    }
    final score = SpokenScore.of(arrival.said, widget.words);
    final look = NotebookLook.of(context, widget.tint);
    flight = _Flight(
      clock: clock,
      score: score,
      arrival: arrival,
      words: widget.words,
      style: widget.style ?? look.line,
      strut: widget.strut,
      hot: look.hot,
      scaler: MediaQuery.textScalerOf(context),
      direction: Directionality.of(context),
      density: MediaQuery.devicePixelRatioOf(context),
    );
    clock.duration = Duration(microseconds: (score.length * 1e6).round());
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || flight == null) return;
      portal.show();
      clock.forward();
    });
  }

  @override
  void dispose() {
    flight?.dispose();
    clock.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final look = NotebookLook.of(context, widget.tint);
    final style = widget.style ?? look.line;
    final text = Text(widget.words, style: style, strutStyle: widget.strut);
    final moving = flight;
    if (moving == null) {
      return clock.isCompleted
          ? text
          : FadeTransition(opacity: clock, child: text);
    }
    return OverlayPortal(
      controller: portal,
      overlayChildBuilder: (context) => Positioned.fill(
        child: IgnorePointer(
          child: ExcludeSemantics(
            child: RepaintBoundary(
              child: CustomPaint(painter: _InAir(moving, box)),
            ),
          ),
        ),
      ),
      child: Semantics(
        label: widget.words,
        child: ExcludeSemantics(
          child: RepaintBoundary(child: _Landing(moving, key: box)),
        ),
      ),
    );
  }
}

class _Sheet {
  _Sheet(
    String text,
    TextStyle style,
    this.words, {
    required double width,
    required TextScaler scaler,
    required TextDirection direction,
    required TextAlign align,
    required double density,
    StrutStyle? strut,
  }) {
    final painter = TextPainter(
      text: TextSpan(
        text: text,
        style: style.copyWith(color: const Color(0xffffffff)),
      ),
      textScaler: scaler,
      textDirection: direction,
      textAlign: align,
      strutStyle: strut,
    )..layout(minWidth: width, maxWidth: width);
    height = painter.height;
    size = scaler.scale(style.fontSize ?? 16);
    grain = density * 1.1;
    places = [
      for (final word in words)
        _around(
          painter.getBoxesForSelection(
            TextSelection(baseOffset: word.start, extentOffset: word.end),
          ),
        ),
    ];
    final recorder = ui.PictureRecorder();
    final canvas = Canvas(recorder)
      ..scale(grain)
      ..translate(_pad, _pad);
    painter.paint(canvas, Offset.zero);
    final picture = recorder.endRecording();
    image = picture.toImageSync(
      ((width + _pad * 2) * grain).ceil(),
      ((height + _pad * 2) * grain).ceil(),
    );
    picture.dispose();
    painter.dispose();
  }

  static const _pad = 6.0;
  final List<WordAt> words;
  late final List<Rect> places;
  late final double height, size, grain;
  late final ui.Image image;

  static Rect _around(List<TextBox> boxes) => boxes.isEmpty
      ? Rect.zero
      : boxes.map((box) => box.toRect()).reduce((a, b) => a.expandToInclude(b));

  Rect cut(int word) {
    final at = places[word].inflate(1.5).shift(const Offset(_pad, _pad));
    return Rect.fromLTRB(
      at.left * grain,
      at.top * grain,
      at.right * grain,
      at.bottom * grain,
    );
  }
}

class _Batch {
  final _turns = <RSTransform>[];
  final _cuts = <Rect>[];
  final _colors = <Color>[];

  void add(
    _Sheet sheet,
    int word,
    Offset centre, {
    required Color color,
    double scale = 1,
    double turn = 0,
  }) {
    if (color.a <= .004) return;
    final cut = sheet.cut(word);
    _cuts.add(cut);
    _colors.add(color);
    _turns.add(
      RSTransform.fromComponents(
        rotation: turn,
        scale: scale / sheet.grain,
        anchorX: cut.width / 2,
        anchorY: cut.height / 2,
        translateX: centre.dx,
        translateY: centre.dy,
      ),
    );
  }

  void draw(Canvas canvas, _Sheet sheet) {
    if (_cuts.isEmpty) return;
    canvas.drawAtlas(
      sheet.image,
      _turns,
      _cuts,
      _colors,
      BlendMode.modulate,
      null,
      Paint()..filterQuality = FilterQuality.medium,
    );
  }
}

class _Flight {
  _Flight({
    required this.clock,
    required this.score,
    required this.arrival,
    required this.words,
    required this.style,
    required this.hot,
    required this.scaler,
    required this.direction,
    required this.density,
    this.strut,
  });
  final AnimationController clock;
  final SpokenScore score;
  final WordsArrival arrival;
  final String words;
  final TextStyle style;
  final Color hot;
  final TextScaler scaler;
  final TextDirection direction;
  final double density;
  final StrutStyle? strut;
  _Sheet? _note, _said;
  double _width = -1;

  double get now => clock.value * score.length;

  _Sheet note(double width) {
    if (_width != width) {
      _note?.image.dispose();
      _width = width;
      _note = _Sheet(
        words,
        style,
        score.note,
        width: width,
        scaler: scaler,
        direction: direction,
        align: TextAlign.start,
        density: density,
        strut: strut,
      );
    }
    return _note!;
  }

  _Sheet get said => _said ??= _Sheet(
    arrival.said,
    arrival.style,
    score.said,
    width: arrival.from.width,
    scaler: scaler,
    direction: direction,
    align: arrival.align,
    density: density,
  );

  Color get ink => style.color ?? const Color(0xffffffff);
  Color get voice => arrival.style.color ?? const Color(0xffffffff);

  void dispose() {
    _note?.image.dispose();
    _said?.image.dispose();
  }
}

double _through(double now, double start, double lasting) =>
    ((now - start) / lasting).clamp(0.0, 1.0);

class _Landing extends LeafRenderObjectWidget {
  const _Landing(this.flight, {super.key});
  final _Flight flight;

  @override
  _RenderLanding createRenderObject(BuildContext context) =>
      _RenderLanding(flight);
}

class _RenderLanding extends RenderBox {
  _RenderLanding(this.flight);
  final _Flight flight;
  double _opened = -1;

  double get _opening => NotebookLook.settle.transform(
    _through(flight.now, 0, SpokenScore.opening),
  );

  void _tick() {
    if ((_opening - _opened).abs() > .0005) {
      markNeedsLayout();
    } else {
      markNeedsPaint();
    }
  }

  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    flight.clock.addListener(_tick);
  }

  @override
  void detach() {
    flight.clock.removeListener(_tick);
    super.detach();
  }

  @override
  void performLayout() {
    _opened = _opening;
    final sheet = flight.note(constraints.maxWidth);
    size = constraints.constrain(
      Size(constraints.maxWidth, sheet.height * _opened),
    );
  }

  @override
  void paint(PaintingContext context, Offset offset) {
    final sheet = flight.note(constraints.maxWidth), now = flight.now;
    final batch = _Batch();
    for (final each in flight.score.flights) {
      if (now < each.start + SpokenScore.fly) continue;
      final cooled = _through(now, each.start + SpokenScore.fly, .3);
      batch.add(
        sheet,
        each.word,
        offset + sheet.places[each.word].center,
        color: Color.lerp(flight.ink, flight.hot, (1 - cooled) * _Air.warmth)!,
      );
    }
    Offset? pen;
    for (final each in flight.score.inked) {
      final through = _through(now, each.start, each.lasting);
      if (through <= 0) continue;
      final at = sheet.places[each.word];
      if (through < 1) {
        pen = offset + Offset.lerp(at.centerLeft, at.centerRight, through)!;
      }
      final eased = Curves.easeOut.transform(through);
      batch.add(
        sheet,
        each.word,
        offset + at.center + Offset(0, 5 * (1 - eased)),
        color: Color.lerp(
          flight.hot,
          flight.ink,
          _through(now, each.start + .08, .34),
        )!.withValues(alpha: eased),
      );
    }
    batch.draw(context.canvas, sheet);
    if (pen != null) {
      const reach = 17.0;
      context.canvas.drawCircle(
        pen,
        reach,
        Paint()
          ..shader = ui.Gradient.radial(
            pen,
            reach,
            [
              flight.hot.withValues(alpha: .8),
              flight.hot.withValues(alpha: .22),
              flight.hot.withValues(alpha: 0),
            ],
            const [0, .3, 1],
          ),
      );
    }
  }
}

abstract final class _Air {
  static const warmth = .55, rising = .2;
  static const path = Cubic(.45, .05, .2, 1);
}

class _InAir extends CustomPainter {
  _InAir(this.flight, this.box) : super(repaint: flight.clock);
  final _Flight flight;
  final GlobalKey box;

  @override
  void paint(Canvas canvas, Size size) {
    final landing = box.currentContext?.findRenderObject();
    if (landing is! RenderBox || !landing.attached || !landing.hasSize) return;
    final home = landing.localToGlobal(Offset.zero);
    final note = flight.note(landing.size.width), said = flight.said;
    final now = flight.now;
    final spoken = _Batch(), written = _Batch();
    final arrival = flight.arrival;
    final risen = Curves.easeOut.transform(_through(now, 0, _Air.rising));
    final start = arrival.from.topLeft - Offset(0, arrival.rise * risen);
    for (final word in flight.score.unused) {
      final gone = _through(now, .04 + word * .012, .4);
      if (gone >= 1) continue;
      spoken.add(
        said,
        word,
        start + said.places[word].center - Offset(0, 9 * gone),
        color: flight.voice.withValues(alpha: 1 - gone),
      );
    }
    final ratio = said.size / note.size;
    for (final (i, each) in flight.score.flights.indexed) {
      final raw = _through(now, each.start, SpokenScore.fly);
      if (raw >= 1) continue;
      final from = start + said.places[each.said].center;
      if (raw <= 0) {
        spoken.add(said, each.said, from, color: flight.voice);
        continue;
      }
      final eased = _Air.path.transform(raw);
      final to = home + note.places[each.word].center;
      final way = to - from;
      final hump = math.sin(eased * math.pi);
      final side = Offset(-way.dy, way.dx) / math.max(1, way.distance);
      final bend = (i.isEven ? 1 : -1) * (12 + (i * 7) % 17) + 8;
      final path = from + way * eased + side * (bend * hump);
      final centre = arrival.floor == null
          ? path
          : Offset(path.dx, math.min(path.dy, math.max(from.dy, to.dy)));
      final grown = (ui.lerpDouble(ratio, 1, eased)! + .1 * hump).clamp(
        .2,
        4.0,
      );
      final warm = raw < .4 ? raw / .4 : 1.0;
      final color = raw < .62
          ? Color.lerp(flight.voice, flight.hot, warm)!
          : Color.lerp(
              flight.hot,
              flight.ink,
              (1 - _Air.warmth) * (raw - .62) / .38,
            )!;
      final swapped = _through(raw, .04, .22);
      final turn = (i.isEven ? 1 : -1) * .07 * hump;
      spoken.add(
        said,
        each.said,
        centre,
        scale: grown / ratio,
        turn: turn,
        color: color.withValues(alpha: 1 - swapped),
      );
      written.add(
        note,
        each.word,
        centre,
        scale: grown,
        turn: turn,
        color: color.withValues(alpha: math.min(1, swapped * 1.4)),
      );
    }
    _sparks(canvas, note, home);
    spoken.draw(canvas, said);
    written.draw(canvas, note);
  }

  void _sparks(Canvas canvas, _Sheet note, Offset home) {
    final light = flight.arrival.light;
    final inked = flight.score.inked;
    if (light == null || inked.isEmpty) return;
    const life = .55, every = .014;
    final begin = inked.first.start - .3, end = inked.last.start;
    final paint = Paint();
    final count = ((end - begin) / every).ceil();
    for (var i = 0; i < count; i++) {
      final born = begin + i * every;
      final age = (flight.now - born) / life;
      if (age <= 0 || age >= 1) continue;
      final due = born + life;
      final aim = inked.lastWhere(
        (each) => each.start <= due,
        orElse: () => inked.first,
      );
      final to = home + note.places[aim.word].center;
      final way = to - light;
      final side = Offset(-way.dy, way.dx) / math.max(1, way.distance);
      final eased = Curves.easeInOut.transform(age);
      final sway =
          math.sin(i * 2.399) * 12 * math.sin(age * math.pi) +
          math.sin(eased * math.pi) * 20;
      paint.color = flight.hot.withValues(alpha: math.sin(age * math.pi) * .9);
      canvas.drawCircle(
        light + way * eased + side * sway,
        1 + (i % 4) * .4,
        paint,
      );
    }
  }

  @override
  bool shouldRepaint(_InAir old) => old.flight != flight;
}
