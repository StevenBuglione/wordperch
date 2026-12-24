import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'jacket.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';
import 'vignette.dart';

class WelcomeBack extends StatelessWidget {
  const WelcomeBack({
    required this.gaps,
    required this.gap,
    required this.choose,
    required this.go,
    super.key,
  });
  final List<Fields> gaps;
  final int gap;
  final ValueChanged<int> choose;
  final VoidCallback go;

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    final now = gaps[gap.clamp(0, gaps.length - 1)];
    final people = now.words('people');
    final open = now.words('open');
    return Stack(
      fit: StackFit.expand,
      children: [
        AnimatedScale(
          scale: 1 + gap * .07,
          duration: motion(context, 1100),
          curve: Curves.easeInOutCubic,
          child: Vignette(now['scene'] ?? 'city'),
        ),
        const DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topCenter,
              end: Alignment.bottomCenter,
              colors: [
                Color(0x66000000),
                Color(0x00000000),
                Color(0xd9000000),
                Color(0xff000000),
              ],
              stops: [0, .22, .6, 1],
            ),
          ),
        ),
        Positioned(
          left: 26,
          right: 26,
          bottom: safe.bottom + 20,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            mainAxisSize: MainAxisSize.min,
            children: [
              AnimatedSize(
                duration: motion(context, 460),
                curve: curve,
                alignment: Alignment.bottomCenter,
                child: Column(
                  key: ValueKey(gap),
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    if (people.isNotEmpty) ...[
                      Row(
                        spacing: 14,
                        children: [
                          for (final (i, person) in people.indexed)
                            Entrance(
                              delay: 200 + i * 130,
                              child: Column(
                                spacing: 6,
                                children: [
                                  Medallion(
                                    letter: person[0],
                                    color: hueFor(person),
                                    size: 54,
                                  ),
                                  Text(
                                    person,
                                    style: type(13.5, weight: FontWeight.w600),
                                  ),
                                ],
                              ),
                            ),
                        ],
                      ),
                      const SizedBox(height: 20),
                    ],
                    Text(
                      now.text('title'),
                      style: type(
                        36,
                        weight: FontWeight.w700,
                        tracking: -1,
                        height: 1.06,
                      ),
                    ),
                    const SizedBox(height: 10),
                    Reveal(now.text('text'), style: type(18, height: 1.42)),
                    for (final (i, question) in open.indexed)
                      Padding(
                        padding: EdgeInsets.only(top: i == 0 ? 18 : 10),
                        child: Entrance(
                          delay: 700 + i * 220,
                          child: Row(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            spacing: 12,
                            children: [
                              Text(
                                '?',
                                style: type(
                                  23,
                                  book: true,
                                  color: BookTint.of(context).glow,
                                  height: 1.05,
                                ),
                              ),
                              Expanded(
                                child: Text(
                                  question,
                                  style: type(16.5, height: 1.36),
                                ),
                              ),
                            ],
                          ),
                        ),
                      ),
                  ],
                ),
              ),
              const SizedBox(height: 22),
              BigButton(now.text('button', 'Keep reading'), go),
              const SizedBox(height: 16),
              Text(
                'You’ve been away for',
                textAlign: TextAlign.center,
                style: type(14, color: cardQuiet),
              ),
              const SizedBox(height: 8),
              Row(
                spacing: 8,
                children: [
                  for (final (i, item) in gaps.indexed)
                    Expanded(
                      child: GestureDetector(
                        onTap: () {
                          Haptics.selection();
                          choose(i);
                        },
                        child: AnimatedContainer(
                          duration: motion(context, 220),
                          height: 44,
                          alignment: Alignment.center,
                          decoration: BoxDecoration(
                            color: i == gap
                                ? const Color(0x4dffffff)
                                : const Color(0x1fffffff),
                            borderRadius: BorderRadius.circular(24),
                          ),
                          child: Text(
                            item.text('away'),
                            style: type(15, weight: FontWeight.w600),
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ],
          ),
        ),
      ],
    );
  }
}

class NightClose extends StatefulWidget {
  const NightClose({
    required this.cover,
    required this.lines,
    required this.kept,
    required this.tomorrow,
    required this.keep,
    super.key,
  });
  final String cover, tomorrow;
  final List<String> lines;
  final int kept;
  final ValueChanged<int> keep;
  @override
  State<NightClose> createState() => _NightCloseState();
}

class _NightCloseState extends State<NightClose>
    with SingleTickerProviderStateMixin {
  late final shut = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 4200),
    value: widget.kept < 0 ? 0 : 1,
  );
  final pages = PageController(viewportFraction: .86);
  int front = 0;

  @override
  void didUpdateWidget(NightClose old) {
    super.didUpdateWidget(old);
    if (old.kept < 0 && widget.kept >= 0) shut.forward();
    if (old.kept >= 0 && widget.kept < 0) shut.value = 0;
  }

  @override
  void dispose() {
    shut.dispose();
    pages.dispose();
    super.dispose();
  }

  double part(double from, double to) => Curves.easeInOutCubic.transform(
    ((shut.value - from) / (to - from)).clamp(0, 1),
  );

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    return AnimatedBuilder(
      animation: shut,
      builder: (context, _) {
        final away = part(0, .22), close = part(.2, .58), dark = part(.55, .9);
        return Stack(
          fit: StackFit.expand,
          children: [
            DecoratedBox(
              decoration: BoxDecoration(
                gradient: RadialGradient(
                  center: const Alignment(0, .1),
                  radius: 1.15,
                  colors: [
                    Color.lerp(
                      const Color(0xff7a4522),
                      const Color(0xff101226),
                      dark,
                    )!,
                    Color.lerp(
                      const Color(0xff1c0e08),
                      const Color(0xff020205),
                      dark,
                    )!,
                  ],
                ),
              ),
            ),
            if (dark > 0)
              Opacity(
                opacity: dark,
                child: const CustomPaint(painter: _QuietSky()),
              ),
            Positioned(
              top: safe.top + 76,
              left: 28,
              right: 28,
              child: Opacity(
                opacity: 1 - away,
                child: Text(
                  'Which line would you like to keep?',
                  style: type(
                    30,
                    weight: FontWeight.w700,
                    tracking: -.8,
                    height: 1.12,
                  ),
                ),
              ),
            ),
            Align(
              alignment: Alignment(0, .12 - .3 * close),
              child: Opacity(
                opacity: part(.12, .3),
                child: _Book(widget.cover, close),
              ),
            ),
            if (away < 1)
              Align(
                alignment: const Alignment(0, .16),
                child: Opacity(
                  opacity: 1 - away,
                  child: SizedBox(
                    height: 320,
                    child: PageView(
                      controller: pages,
                      onPageChanged: (i) => setState(() => front = i),
                      children: [
                        for (final line in widget.lines)
                          Padding(
                            padding: const EdgeInsets.symmetric(horizontal: 7),
                            child: DecoratedBox(
                              decoration: BoxDecoration(
                                borderRadius: BorderRadius.circular(28),
                                gradient: const LinearGradient(
                                  begin: Alignment.topLeft,
                                  end: Alignment.bottomRight,
                                  colors: [
                                    Color(0xfff8ead4),
                                    Color(0xffdfc09a),
                                  ],
                                ),
                              ),
                              child: Padding(
                                padding: const EdgeInsets.all(28),
                                child: Center(
                                  child: Text(
                                    line,
                                    style: type(
                                      24,
                                      book: true,
                                      color: const Color(0xff33201a),
                                      height: 1.42,
                                      optical: true,
                                    ),
                                  ),
                                ),
                              ),
                            ),
                          ),
                      ],
                    ),
                  ),
                ),
              ),
            if (away < 1)
              Positioned(
                left: 40,
                right: 40,
                bottom: safe.bottom + 26,
                child: Opacity(
                  opacity: 1 - away,
                  child: BigButton('Keep this one', () => widget.keep(front)),
                ),
              ),
            if (dark > .3)
              Positioned(
                left: 36,
                right: 36,
                bottom: safe.bottom + 64,
                child: Opacity(
                  opacity: part(.72, 1),
                  child: Column(
                    spacing: 16,
                    children: [
                      Text(
                        widget.lines[widget.kept.clamp(
                          0,
                          widget.lines.length - 1,
                        )],
                        textAlign: TextAlign.center,
                        style: type(
                          20,
                          book: true,
                          color: const Color(0xffe9dcc9),
                          height: 1.42,
                          optical: true,
                        ),
                      ),
                      Text(
                        widget.tomorrow,
                        textAlign: TextAlign.center,
                        style: type(16, color: cardQuiet, height: 1.4),
                      ),
                    ],
                  ),
                ),
              ),
          ],
        );
      },
    );
  }
}

class _Book extends StatelessWidget {
  const _Book(this.cover, this.closed);
  final String cover;
  final double closed;
  @override
  Widget build(BuildContext context) {
    const width = 172.0;
    final angle = (1 - closed) * math.pi * .94;
    final flat = angle > math.pi / 2;
    return SizedBox(
      width: width * 2,
      height: width * 1.5,
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          Positioned(
            left: width / 2 + width / 2 * (1 - closed),
            child: Container(
              width: width - 3,
              height: width * 1.5,
              decoration: const BoxDecoration(
                borderRadius: BorderRadius.horizontal(
                  right: Radius.circular(7),
                ),
                gradient: LinearGradient(
                  colors: [Color(0xffb99b78), Color(0xfff6e8d2)],
                  stops: [0, .22],
                ),
                boxShadow: [
                  BoxShadow(color: Color(0x99000000), blurRadius: 40),
                ],
              ),
            ),
          ),
          Positioned(
            left: width / 2 + width / 2 * (1 - closed),
            child: Transform(
              alignment: Alignment.centerLeft,
              transform: Matrix4.identity()
                ..setEntry(3, 2, .0011)
                ..rotateY(angle),
              child: flat
                  ? Container(
                      width: width,
                      height: width * 1.5,
                      decoration: const BoxDecoration(
                        borderRadius: BorderRadius.horizontal(
                          right: Radius.circular(7),
                        ),
                        gradient: LinearGradient(
                          colors: [Color(0xffb99b78), Color(0xfff6e8d2)],
                          stops: [0, .22],
                        ),
                      ),
                    )
                  : Jacket(cover, width: width),
            ),
          ),
        ],
      ),
    );
  }
}

class _QuietSky extends CustomPainter {
  const _QuietSky();
  @override
  void paint(Canvas canvas, Size size) {
    final random = math.Random(12);
    for (var i = 0; i < 70; i++) {
      canvas.drawCircle(
        Offset(
          random.nextDouble() * size.width,
          random.nextDouble() * size.height * .7,
        ),
        .5 + random.nextDouble(),
        Paint()
          ..color = Colors.white.withValues(
            alpha: .15 + random.nextDouble() * .5,
          ),
      );
    }
  }

  @override
  bool shouldRepaint(_QuietSky old) => false;
}

class CoverDoor extends StatefulWidget {
  const CoverDoor({
    required this.cover,
    required this.title,
    required this.detail,
    required this.open,
    super.key,
  });
  final String cover, title, detail;
  final VoidCallback open;
  @override
  State<CoverDoor> createState() => _CoverDoorState();
}

class _CoverDoorState extends State<CoverDoor>
    with SingleTickerProviderStateMixin {
  late final swing = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1500),
  );

  @override
  void dispose() {
    swing.dispose();
    super.dispose();
  }

  Future<void> enter() async {
    if (swing.isAnimating) return;
    Haptics.open();
    await swing.forward().orCancel;
    if (mounted) widget.open();
  }

  @override
  Widget build(BuildContext context) => GestureDetector(
    onTap: enter,
    child: AnimatedBuilder(
      animation: swing,
      builder: (context, _) {
        final t = Curves.easeInCubic.transform(swing.value);
        final angle = Curves.easeInOutCubic.transform(
          (swing.value * 1.3).clamp(0, 1),
        );
        return ColoredBox(
          color: Color.lerp(
            const Color(0xff0c090c),
            const Color(0xff241536),
            t,
          )!,
          child: Stack(
            alignment: Alignment.center,
            children: [
              Transform.scale(
                scale: 1 + t * 5.4,
                child: SizedBox(
                  width: 236,
                  height: 354,
                  child: Stack(
                    clipBehavior: Clip.none,
                    children: [
                      Container(
                        decoration: BoxDecoration(
                          borderRadius: BorderRadius.circular(9),
                          gradient: const LinearGradient(
                            begin: Alignment.topCenter,
                            end: Alignment.bottomCenter,
                            colors: [
                              Color(0xff241536),
                              Color(0xff7a3148),
                              Color(0xffffb27a),
                            ],
                          ),
                          boxShadow: [
                            BoxShadow(
                              color: const Color(
                                0xffff9a6a,
                              ).withValues(alpha: .7 * angle),
                              blurRadius: 90,
                            ),
                          ],
                        ),
                      ),
                      Transform(
                        alignment: Alignment.centerLeft,
                        transform: Matrix4.identity()
                          ..setEntry(3, 2, .0012)
                          ..rotateY(-angle * 1.9),
                        child: Jacket(widget.cover, width: 236, radius: 9),
                      ),
                    ],
                  ),
                ),
              ),
              Positioned(
                left: 30,
                right: 30,
                bottom: MediaQuery.paddingOf(context).bottom + 58,
                child: Opacity(
                  opacity: (1 - swing.value * 4).clamp(0, 1),
                  child: Column(
                    spacing: 6,
                    children: [
                      Text(
                        widget.title,
                        style: type(34, weight: FontWeight.w700, tracking: -1),
                      ),
                      Text(
                        widget.detail,
                        textAlign: TextAlign.center,
                        style: type(16.5, color: cardQuiet, height: 1.4),
                      ),
                    ],
                  ),
                ),
              ),
            ],
          ),
        );
      },
    ),
  );
}
