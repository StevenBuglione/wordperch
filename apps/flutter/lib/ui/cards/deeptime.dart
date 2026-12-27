import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/figures.dart';
import '../motion.dart';
import '../scene/scene_view.dart';
import '../scene/spec.dart';
import '../typography.dart';
import 'models.dart';
import 'shell.dart';
import 'world_paint.dart';

String spanCount(double value, String style) {
  final n = value.abs();
  if (style == 'year') {
    return value < 0 ? '${n.round()} BC' : '${value.round()}';
  }
  if (style == 'clock') {
    final minutes = (value * 60).round();
    return '${minutes ~/ 60}:${'${minutes % 60}'.padLeft(2, '0')}';
  }
  if (n >= 995e6) return '${(value / 1e9).toStringAsFixed(2)} billion';
  if (n >= 1e6) return '${(value / 1e6).round()} million';
  final whole = n > 3000 ? (value / 1000).round() * 1000 : value.round();
  return '$whole'.replaceAllMapped(
    RegExp(r'(\d)(?=(\d{3})+$)'),
    (m) => '${m[1]},',
  );
}

class DeepTime extends StatefulWidget {
  const DeepTime({
    required this.eras,
    required this.from,
    required this.to,
    required this.unit,
    required this.count,
    required this.last,
    required this.lastNote,
    required this.hint,
    required this.closing,
    super.key,
  });
  final List<Fields> eras;
  final double from, to;
  final String unit, count, last, lastNote, hint, closing;
  @override
  State<DeepTime> createState() => _DeepTimeState();
}

class _DeepTimeState extends State<DeepTime> {
  static const long = 5200.0;
  final scroll = ScrollController();

  @override
  void dispose() {
    scroll.dispose();
    super.dispose();
  }

  double along(double value) => widget.to == widget.from
      ? 0
      : ((value - widget.from) / (widget.to - widget.from)).clamp(0.0, 1.0);

  Widget picture(double offset) {
    final eras = widget.eras;
    if (eras.isEmpty) return const SizedBox.shrink();
    double begins(int i) => along(eras[i].number('start')) * long;
    var i = 0;
    while (i + 1 < eras.length && offset > begins(i + 1)) {
      i++;
    }
    final fade = i + 1 < eras.length
        ? smooth((offset - begins(i + 1) + 240) / 240)
        : 0.0;
    return Stack(
      fit: StackFit.expand,
      children: [
        _Backdrop(eras[i], key: ValueKey(i)),
        if (fade > 0)
          Opacity(
            key: ValueKey(i + 1),
            opacity: fade,
            child: _Backdrop(eras[i + 1]),
          ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final safe = MediaQuery.paddingOf(context);
      final high = box.maxHeight;
      return AnimatedBuilder(
        animation: scroll,
        builder: (context, _) {
          final offset = scroll.hasClients ? scroll.offset : 0.0;
          final at = (offset / long).clamp(0.0, 1.0);
          final done = at > .9985 && widget.last.isNotEmpty;
          final end = smooth((at - .985) / .015);
          return Stack(
            fit: StackFit.expand,
            children: [
              picture(offset),
              IgnorePointer(
                child: ColoredBox(
                  color: Color.fromRGBO(6, 5, 12, .14 + .52 * end),
                ),
              ),
              SingleChildScrollView(
                controller: scroll,
                child: SizedBox(
                  height: long + high,
                  child: Stack(
                    children: [
                      for (final e in widget.eras)
                        Positioned(
                          left: 22,
                          right: 56,
                          top: along(e.number('start')) * long + high * .44,
                          child: Opacity(
                            opacity: smooth(
                              (along(e.number('start')) * long +
                                      high * .44 -
                                      offset -
                                      safe.top -
                                      120) /
                                  70,
                            ),
                            child: _Age(e, _range(e)),
                          ),
                        ),
                    ],
                  ),
                ),
              ),
              Positioned(
                left: 0,
                right: 0,
                top: 0,
                height: safe.top + 170,
                child: const IgnorePointer(
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      gradient: LinearGradient(
                        begin: Alignment.topCenter,
                        end: Alignment.bottomCenter,
                        colors: [
                          Color(0xb3000000),
                          Color(0x80000000),
                          Color(0x00000000),
                        ],
                      ),
                    ),
                  ),
                ),
              ),
              Positioned(
                left: 22,
                right: 22,
                top: safe.top + 58,
                child: IgnorePointer(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        done
                            ? widget.last
                            : _span(mixed(widget.from, widget.to, at)),
                        style: type(
                          44,
                          weight: FontWeight.w700,
                          tracking: -1.8,
                          height: 1,
                        ),
                      ),
                      Text(
                        done ? widget.lastNote : widget.unit,
                        style: type(16, color: const Color(0xffe2dedb)),
                      ),
                      const SizedBox(height: 14),
                      AnimatedOpacity(
                        opacity: at < .005 ? 1 : 0,
                        duration: motion(context, 300),
                        child: Text(
                          widget.hint,
                          style: type(15, color: const Color(0xffffe0ae)),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
              Positioned(
                right: 18,
                top: safe.top + 150,
                bottom: safe.bottom + 40,
                width: 12,
                child: IgnorePointer(
                  child: CustomPaint(
                    painter: _Core(at, [
                      for (final e in widget.eras)
                        (
                          along(e.number('start')),
                          e['end'] == null ? null : along(e.number('end')),
                          colorNamed(e.text('color')) ??
                              hueFor(e.text('title')),
                        ),
                    ]),
                  ),
                ),
              ),
              Positioned(
                left: 22,
                right: 40,
                top: safe.top + 160,
                child: IgnorePointer(
                  child: Opacity(
                    opacity: end,
                    child: Text(
                      widget.closing,
                      style: type(
                        25,
                        book: true,
                        weight: FontWeight.w500,
                        height: 1.32,
                      ),
                    ),
                  ),
                ),
              ),
            ],
          );
        },
      );
    },
  );

  String _range(Fields e) => e['end'] == null
      ? ''
      : '${_span(e.number('start'))} to ${_span(e.number('end'))}';

  String _span(double value) => figuresIn(
    Localizations.localeOf(context).languageCode,
    spanCount(value, widget.count),
  );
}

class _Backdrop extends StatelessWidget {
  const _Backdrop(this.era, {super.key});
  final Fields era;

  @override
  Widget build(BuildContext context) {
    if (era['scene'] != null) return SceneView(era['scene']);
    final color = colorNamed(era.text('color')) ?? hueFor(era.text('title'));
    return DecoratedBox(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            Color.lerp(color, const Color(0xff08080f), .82)!,
            Color.lerp(color, const Color(0xff08080f), .3)!,
          ],
        ),
      ),
      child: Align(
        alignment: const Alignment(0, .62),
        child: SizedBox.square(
          dimension: 230,
          child: Ambient(
            seconds: 7,
            builder: (context, turn, child) => Transform.translate(
              offset: Offset(0, 6 * wave(turn)),
              child: child,
            ),
            child: ThingIcon(era.text('thing')),
          ),
        ),
      ),
    );
  }
}

class _Age extends StatelessWidget {
  const _Age(this.a, this.range);
  final Fields a;
  final String range;
  @override
  Widget build(BuildContext context) {
    const shade = [
      Shadow(color: Color(0xcc000000), blurRadius: 14),
      Shadow(color: Color(0x99000000), blurRadius: 4),
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 3,
      children: [
        if (range.isNotEmpty)
          Text(
            range,
            style: type(
              14,
              weight: FontWeight.w600,
              color: const Color(0xffffe0ae),
            ).copyWith(shadows: shade),
          ),
        Text(
          a.text('title'),
          style: type(
            27,
            book: true,
            weight: FontWeight.w500,
            height: 1.12,
            tracking: -.3,
          ).copyWith(shadows: shade),
        ),
        Text(
          a.text('text'),
          style: type(
            15.5,
            color: const Color(0xfff0ebe7),
            height: 1.38,
          ).copyWith(shadows: shade),
        ),
      ],
    );
  }
}

class _Core extends CustomPainter {
  const _Core(this.at, this.eras);
  final double at;
  final List<(double, double?, Color)> eras;

  @override
  void paint(Canvas canvas, Size size) {
    final all = RRect.fromRectAndRadius(
      Rect.fromLTWH(3, 0, 6, size.height),
      const Radius.circular(3),
    );
    canvas
      ..save()
      ..clipRRect(all)
      ..drawRect(Offset.zero & size, Paint()..color = const Color(0x40ffffff));
    for (final (i, (start, end, color)) in eras.indexed) {
      final to = end ?? eras.elementAtOrNull(i + 1)?.$1 ?? 1;
      canvas.drawRect(
        Rect.fromLTRB(
          0,
          start * size.height,
          12,
          math.max(start * size.height + 2, to * size.height),
        ),
        Paint()..color = color,
      );
    }
    canvas.restore();
    final y = size.height * at;
    canvas.drawCircle(Offset(6, y), 8, glowPaint(const Color(0xaaffffff), 5));
    canvas.drawCircle(Offset(6, y), 5.5, Paint()..color = Colors.white);
  }

  @override
  bool shouldRepaint(_Core old) => old.at != at || old.eras != eras;
}
