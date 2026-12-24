import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../reader/perch/pace.dart';
import '../../reader/perch/palette.dart';
import '../../reader/perch/pieces.dart';
import '../../ui/typography.dart';
import 'bird.dart';
import 'facts.dart';

class LetterOpening extends StatefulWidget {
  const LetterOpening(this.from, this.facts, {required this.close, super.key});
  final Rect from;
  final HomeFacts facts;
  final VoidCallback close;

  @override
  State<LetterOpening> createState() => _LetterOpeningState();
}

class _LetterOpeningState extends State<LetterOpening>
    with SingleTickerProviderStateMixin {
  late final _along = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 1500),
  );
  bool _begun = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_begun) return;
    _begun = true;
    if (MediaQuery.disableAnimationsOf(context)) {
      _along.value = 1;
    } else {
      _along.forward().ignore();
    }
  }

  @override
  void dispose() {
    _along.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final palette = perchPalette(context);
    final dark = palette.dark;
    final full = Offset.zero & MediaQuery.sizeOf(context);
    return AnimatedBuilder(
      animation: _along,
      child: LetterPage(widget.facts, close: widget.close),
      builder: (context, page) {
        final t = _along.value;
        final near = Rect.fromCenter(
          center: Offset(full.center.dx, full.height * .42),
          width: 232,
          height: 155,
        );
        final envelope = Rect.lerp(
          widget.from,
          near,
          Curves.easeInOutCubic.transform(seg(t, 0, .36)),
        )!;
        final flap = smooth(seg(t, .32, .48));
        final out = Curves.easeOutCubic.transform(seg(t, .46, .64));
        final grown = Curves.easeInOutCubic.transform(seg(t, .6, .93));
        final gone = grown * grown;
        final falling = envelope.shift(Offset(0, 460 * gone));
        final slip = Rect.fromLTWH(
          envelope.left + 9,
          envelope.top + 9 - envelope.height * .74 * out,
          envelope.width - 18,
          envelope.height - 18,
        );
        final paper = Rect.lerp(slip, full, grown)!;
        Widget drawn(void Function(Canvas) paint) =>
            Positioned.fill(child: CustomPaint(painter: _Drawn(paint, t)));
        return Stack(
          children: [
            Positioned.fill(
              child: ColoredBox(
                color: palette.ground.withValues(alpha: .6 * seg(t, .05, .4)),
              ),
            ),
            if (flap >= .5 && t < .93)
              drawn((canvas) => paintFlap(canvas, falling, flap, dark: dark)),
            if (out > 0 && grown <= 0) _sheet(paper, 0, palette, full, page!),
            if (t < .93)
              drawn(
                (canvas) =>
                    paintEnvelope(canvas, falling, dark: dark, open: flap),
              ),
            if (grown > 0) _sheet(paper, grown, palette, full, page!),
          ],
        );
      },
    );
  }

  Widget _sheet(
    Rect at,
    double grown,
    PerchPalette palette,
    Rect full,
    Widget page,
  ) => Positioned.fromRect(
    rect: at,
    child: ClipRRect(
      borderRadius: BorderRadius.circular(
        mix(5, 0, grown) + 30 * math.sin(math.pi * grown),
      ),
      child: ColoredBox(
        color: Color.lerp(
          Color.lerp(
            const Color(0xfffffcf5),
            const Color(0xffcdb48a),
            palette.dark ? seg(grown, .1, .6) : 0,
          ),
          LetterPage.paper(palette),
          smooth(seg(grown, .3, 1)),
        )!,
        child: Opacity(
          opacity: smooth(seg(_along.value, .8, 1)),
          child: OverflowBox(
            alignment: Alignment.topCenter,
            minWidth: full.width,
            maxWidth: full.width,
            minHeight: full.height,
            maxHeight: full.height,
            child: page,
          ),
        ),
      ),
    ),
  );
}

class _Drawn extends CustomPainter {
  const _Drawn(this.draw, this.at);
  final void Function(Canvas) draw;
  final double at;

  @override
  void paint(Canvas canvas, Size size) => draw(canvas);

  @override
  bool shouldRepaint(_Drawn old) => old.at != at;
}

class LetterPage extends StatelessWidget {
  const LetterPage(this.facts, {required this.close, super.key});
  final HomeFacts facts;
  final VoidCallback close;

  static const news = [
    'Turn pages by tapping either edge.',
    'Notes find their book again after you move a library.',
    'Large books open sooner.',
  ];

  static Color paper(PerchPalette palette) =>
      palette.dark ? const Color(0xff1b1713) : const Color(0xfffbf4e6);

  @override
  Widget build(BuildContext context) {
    final palette = perchPalette(context);
    final edges = MediaQuery.paddingOf(context);
    final ink = palette.dark
        ? const Color(0xfff6f0e4)
        : const Color(0xff1d1915);
    final quiet = ink.withValues(alpha: .74);
    return Padding(
      padding: EdgeInsets.fromLTRB(28, edges.top + 40, 28, edges.bottom + 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Expanded(
            child: SingleChildScrollView(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Text(
                    'What’s new in ${facts.newer}',
                    style: type(
                      38,
                      book: true,
                      weight: FontWeight.w500,
                      tracking: -.8,
                      height: 1.12,
                      color: ink,
                    ),
                  ),
                  const SizedBox(height: 26),
                  for (final line in news)
                    Padding(
                      padding: const EdgeInsets.only(bottom: 18),
                      child: Text(
                        line,
                        style: type(22, book: true, height: 1.36, color: ink),
                      ),
                    ),
                  const SizedBox(height: 10),
                  Text(
                    'Your server backs itself up first. If the new version '
                    'doesn’t work, it goes back to ${facts.version} by itself.',
                    style: type(17, height: 1.42, tracking: -.2, color: quiet),
                  ),
                ],
              ),
            ),
          ),
          PerchButton('Update now', () {}),
          Center(child: PerchLink('Not now', close)),
        ],
      ),
    );
  }
}
