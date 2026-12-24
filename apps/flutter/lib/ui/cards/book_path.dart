import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'jacket.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'shell.dart';

class BookPath extends StatefulWidget {
  const BookPath({
    required this.weeks,
    required this.at,
    required this.pick,
    super.key,
  });
  final List<Fields> weeks;
  final int at;
  final ValueChanged<int> pick;
  @override
  State<BookPath> createState() => _BookPathState();
}

class _BookPathState extends State<BookPath> {
  static Offset stop(int i, int n, Size size) => Offset(
    size.width * (.5 + (i.isEven ? -.2 : .2) * (1 - i / n * .45)),
    size.height * (.9 - i / (n - 1) * .69),
  );

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final n = widget.weeks.length;
      final size = Size(box.maxWidth, box.maxHeight - 152);
      final f = widget.weeks[widget.at.clamp(0, n - 1)];
      return Column(
        children: [
          SizedBox(
            width: size.width,
            height: size.height,
            child: Stack(
              clipBehavior: Clip.none,
              children: [
                Positioned.fill(
                  child: Follow(
                    widget.at.toDouble(),
                    ms: 1300,
                    (context, at) => Ambient(
                      seconds: 14,
                      builder: (context, turn, _) => ClipRect(
                        child: CustomPaint(painter: _Mountain(n, at, turn)),
                      ),
                    ),
                  ),
                ),
                for (var i = n - 1; i >= 0; i--) _stop(i, n, size),
              ],
            ),
          ),
          Expanded(
            child: Padding(
              padding: const EdgeInsets.fromLTRB(24, 8, 24, 0),
              child: AnimatedSwitcher(
                duration: motion(context, 420),
                child: Row(
                  key: ValueKey('${widget.at}${f.text('read')}'),
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 16,
                  children: [
                    _Cover(f.text('cover')),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        spacing: 4,
                        children: [
                          Text(
                            f.text('title'),
                            style: type(
                              20,
                              weight: FontWeight.w700,
                              tracking: -.3,
                              height: 1.18,
                            ),
                          ),
                          Text(
                            '${f.text('read')}. ${f.text('minutes')} min a day',
                            style: type(15, color: const Color(0xffffcf96)),
                          ),
                          Text(
                            f.text('why'),
                            style: type(
                              16,
                              book: true,
                              color: const Color(0xffdcd8d3),
                              height: 1.3,
                            ),
                          ),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ],
      );
    },
  );

  Widget _stop(int i, int n, Size size) {
    final p = stop(i, n, size);
    final on = i == widget.at, past = i < widget.at;
    final d = 46.0 - i * 2.4;
    return Positioned(
      left: p.dx - 32,
      top: p.dy - 32,
      child: Semantics(
        button: true,
        label: 'Week ${i + 1}',
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: () {
            Haptics.selection();
            widget.pick(i);
          },
          child: SizedBox.square(
            dimension: 64,
            child: Center(
              child: AnimatedContainer(
                duration: motion(context, 420),
                curve: const Cubic(.2, 1.4, .4, 1),
                width: on ? d + 12 : d,
                height: on ? d + 12 : d,
                alignment: Alignment.center,
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: on
                      ? Colors.white
                      : past
                      ? const Color(0xffffc27a)
                      : const Color(0xe62d3350),
                  border: Border.all(
                    color: on || past ? Colors.white : const Color(0x99ffffff),
                    width: 1.5,
                  ),
                  boxShadow: [
                    BoxShadow(
                      color: on
                          ? const Color(0xccffb765)
                          : const Color(0x66000000),
                      blurRadius: on ? 26 : 9,
                    ),
                  ],
                ),
                child: Text(
                  '${i + 1}',
                  style: type(
                    on ? 23 : 18,
                    weight: FontWeight.w700,
                    height: 1,
                    color: on || past ? const Color(0xff3a2210) : Colors.white,
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _Mountain extends CustomPainter {
  _Mountain(this.n, this.at, this.turn);
  final int n;
  final double at, turn;
  @override
  void paint(Canvas canvas, Size size) {
    final all = Offset.zero & size;
    canvas.drawRect(
      all,
      Paint()
        ..shader = const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            Color(0x001d2b52),
            Color(0xff3a3f77),
            Color(0xffd97f6b),
            Color(0xffffc98a),
          ],
          stops: [0, .16, .52, .8],
        ).createShader(all),
    );
    final sun = Offset(size.width * .5, size.height * .34);
    canvas.drawCircle(sun, 90, glowPaint(const Color(0xffffe3a6), 44, .7));
    void ridge(double base, double high, Color top, Color low, int seed) {
      final path = Path()..moveTo(0, size.height);
      for (var i = 0; i <= 24; i++) {
        final u = i / 24;
        final peak = math.exp(-math.pow((u - .5) * 3.1, 2));
        final rough =
            math.sin(i * 2.3 + seed) * .018 + math.sin(i * 5.1 + seed) * .011;
        path.lineTo(
          u * size.width,
          size.height * (base - (base - high) * peak + rough),
        );
      }
      path
        ..lineTo(size.width, size.height)
        ..close();
      canvas.drawPath(
        path,
        Paint()
          ..shader =
              LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: [top, low],
              ).createShader(
                Rect.fromLTRB(0, size.height * high, size.width, size.height),
              ),
      );
    }

    ridge(.6, .37, const Color(0xffa3678a), const Color(0xff7a4c78), 4);
    for (var i = 0; i < 3; i++) {
      final x = ((turn + i * .37) % 1.3 - .15) * size.width;
      canvas.drawOval(
        Rect.fromCenter(
          center: Offset(x, size.height * (.46 + i * .06)),
          width: 190,
          height: 25,
        ),
        glowPaint(const Color(0xffffe0c4), 17, .4),
      );
    }
    ridge(.86, .13, const Color(0xff6e4d80), const Color(0xff1d1a35), 1);
    final cap = Path()
      ..moveTo(size.width * .5, size.height * .123)
      ..lineTo(size.width * .575, size.height * .185)
      ..lineTo(size.width * .53, size.height * .176)
      ..lineTo(size.width * .5, size.height * .2)
      ..lineTo(size.width * .465, size.height * .172)
      ..lineTo(size.width * .425, size.height * .188)
      ..close();
    canvas.drawPath(cap, Paint()..color = const Color(0xfffff1dd));

    final path = Path();
    final first = _BookPathState.stop(0, n, size);
    path
      ..moveTo(size.width * .5, size.height + 8)
      ..quadraticBezierTo(first.dx, size.height, first.dx, first.dy);
    for (var i = 1; i < n; i++) {
      final a = _BookPathState.stop(i - 1, n, size);
      final b = _BookPathState.stop(i, n, size);
      final my = (a.dy + b.dy) / 2;
      path.cubicTo(a.dx, my, b.dx, my, b.dx, b.dy);
    }
    final trail = Paint()
      ..style = PaintingStyle.stroke
      ..strokeCap = StrokeCap.round
      ..strokeWidth = 7
      ..color = const Color(0x4dfff0d8);
    canvas.drawPath(path, trail);
    final metric = path.computeMetrics().first;
    final here = _BookPathState.stop(at.floor().clamp(0, n - 1), n, size);
    final next = _BookPathState.stop(at.ceil().clamp(0, n - 1), n, size);
    final y = here.dy + (next.dy - here.dy) * (at - at.floor());
    var a = 0.0, b = metric.length;
    for (var i = 0; i < 18; i++) {
      final m = (a + b) / 2;
      metric.getTangentForOffset(m)!.position.dy > y ? a = m : b = m;
    }
    final lit = metric.extractPath(0, a);
    canvas.drawPath(
      lit,
      glowPaint(const Color(0xffffb65c), 8, .8)
        ..style = PaintingStyle.stroke
        ..strokeWidth = 9,
    );
    canvas.drawPath(
      lit,
      trail
        ..strokeWidth = 5
        ..color = const Color(0xffffd9a0),
    );
    final fade = Rect.fromLTRB(0, size.height - 70, size.width, size.height);
    canvas.drawRect(
      fade,
      Paint()
        ..shader = const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [Color(0x00000000), Color(0xff030306)],
        ).createShader(fade),
    );
  }

  @override
  bool shouldRepaint(_Mountain old) => true;
}

class _Cover extends StatelessWidget {
  const _Cover(this.cover);
  final String cover;
  @override
  Widget build(BuildContext context) {
    if (!Jacket.painted(cover)) return Jacket(cover, width: 88);
    final (title, author, top, low) = Jacket.read(cover);
    return Container(
      width: 88,
      height: 132,
      padding: const EdgeInsets.fromLTRB(9, 11, 9, 9),
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(7),
        gradient: LinearGradient(
          begin: Alignment.topLeft,
          end: Alignment.bottomRight,
          colors: [top, low],
        ),
        boxShadow: const [
          BoxShadow(
            color: Color(0x90000000),
            blurRadius: 24,
            offset: Offset(0, 12),
          ),
        ],
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                for (final word in title.split(' '))
                  FittedBox(
                    fit: BoxFit.scaleDown,
                    child: Text(
                      word,
                      textScaler: TextScaler.noScaling,
                      style: type(
                        15,
                        book: true,
                        weight: FontWeight.w600,
                        color: const Color(0xfffdf6e6),
                        height: 1.12,
                      ),
                    ),
                  ),
              ],
            ),
          ),
          Text(
            author,
            maxLines: 2,
            overflow: TextOverflow.ellipsis,
            textScaler: TextScaler.noScaling,
            style: type(12, color: const Color(0xc8fdf6e6), height: 1.2),
          ),
        ],
      ),
    );
  }
}
