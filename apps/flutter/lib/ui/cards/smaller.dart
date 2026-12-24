import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';

class SayItSmaller extends StatefulWidget {
  const SayItSmaller({
    required this.words,
    required this.goals,
    required this.lost,
    super.key,
  });
  final List<Fields> words, goals, lost;
  @override
  State<SayItSmaller> createState() => _SayItSmallerState();
}

class _SayItSmallerState extends State<SayItSmaller> {
  final gone = <int>{};
  int stage = 0;

  int get left => widget.words.length - gone.length;
  int get goal => widget.goals[stage].whole('count');

  void drop(int i) {
    Haptics.selection();
    setState(() => gone.contains(i) ? gone.remove(i) : gone.add(i));
  }

  Map<int, String> tidy() {
    final out = <int, String>{};
    var opening = true;
    int? latest;
    for (final (i, w) in widget.words.indexed) {
      final raw = w.text('text');
      if (!gone.contains(i)) {
        out[i] = opening ? raw[0].toUpperCase() + raw.substring(1) : raw;
        opening = false;
        latest = i;
      }
      if (!raw.endsWith('.')) continue;
      if (latest != null) {
        out[latest] = '${out[latest]!.replaceAll(RegExp(r'[.,]$'), '')}.';
      }
      latest = null;
      opening = true;
    }
    return out;
  }

  void suggest() {
    Haptics.press();
    setState(() {
      gone
        ..clear()
        ..addAll([
          for (final (i, w) in widget.words.indexed)
            if (w.whole('keep') <= stage) i,
        ]);
    });
  }

  double sizeFor(double height) {
    final n = left;
    return n > 34
        ? 23
        : n > 20
        ? 27
        : n > 10
        ? 33
        : 44;
  }

  @override
  Widget build(BuildContext context) {
    final lost = [
      for (final f in widget.lost)
        if (f['words'] case final List<Object?> need
            when need.any(gone.contains))
          f.text('text'),
    ];
    final met = left <= goal;
    return Column(
      children: [
        Expanded(
          child: LayoutBuilder(builder: (context, box) => _cloud(box.biggest)),
        ),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 24),
          child: SizedBox(
            height: 74,
            child: AnimatedSwitcher(
              duration: motion(context, 340),
              child: Align(
                key: ValueKey(lost.join()),
                alignment: Alignment.centerLeft,
                child: Text(
                  lost.isEmpty
                      ? 'Tap the words you can live without.'
                      : 'What got lost: ${lost.join(', ')}.',
                  maxLines: 3,
                  overflow: TextOverflow.ellipsis,
                  style: type(
                    16,
                    color: lost.isEmpty ? cardQuiet : const Color(0xffffc2a3),
                    height: 1.34,
                  ),
                ),
              ),
            ),
          ),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(24, 8, 24, 10),
          child: Row(
            spacing: 12,
            children: [
              Expanded(
                child: Follow(
                  left.toDouble(),
                  ms: 400,
                  (context, n) => CustomPaint(
                    size: const Size(double.infinity, 52),
                    painter: _Shrink(
                      n / widget.words.length,
                      goal / widget.words.length,
                      '$left words, aiming for $goal',
                      met,
                    ),
                  ),
                ),
              ),
              SizedBox(
                width: 132,
                child: met
                    ? BigButton(
                        stage < widget.goals.length - 1
                            ? 'Smaller'
                            : 'Start over',
                        () => setState(() {
                          if (stage < widget.goals.length - 1) {
                            stage++;
                          } else {
                            stage = 0;
                            gone.clear();
                          }
                        }),
                      )
                    : BigButton('Show me', suggest, quiet: true),
              ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _cloud(Size size) {
    final font = sizeFor(size.height);
    final style = type(
      font,
      book: true,
      weight: FontWeight.w500,
      height: 1.3,
      optical: true,
      tracking: font > 40 ? -.8 : 0,
    );
    final spots = <int, Offset>{};
    final shown = tidy();
    var x = 24.0, y = 18.0;
    final row = font * 1.42;
    for (var i = 0; i < widget.words.length; i++) {
      if (gone.contains(i)) continue;
      final painter = TextPainter(
        text: TextSpan(text: shown[i], style: style),
        textDirection: TextDirection.ltr,
      )..layout();
      if (x + painter.width > size.width - 22) {
        x = 24;
        y += row;
      }
      spots[i] = Offset(x, y);
      x += painter.width + font * .27;
    }
    final lift = math.max(0.0, (size.height - y - row - 20) * .4);
    return Stack(
      children: [
        for (final (i, w) in widget.words.indexed)
          AnimatedPositioned(
            key: ValueKey(i),
            duration: motion(context, gone.contains(i) ? 1500 : 780),
            curve: gone.contains(i)
                ? Curves.easeInCubic
                : const Cubic(.2, 1, .3, 1),
            left: spots[i]?.dx ?? 30 + (i * 53 % 290).toDouble(),
            top:
                (spots[i]?.dy ?? size.height + 40 + i % 5 * 9) +
                (spots.containsKey(i) ? lift : 0),
            child: AnimatedOpacity(
              duration: motion(context, 1100),
              opacity: gone.contains(i) ? 0 : 1,
              child: AnimatedRotation(
                turns: gone.contains(i) ? (i % 2 == 0 ? .1 : -.12) : 0,
                duration: motion(context, 1500),
                child: GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTap: () => drop(i),
                  child: AnimatedDefaultTextStyle(
                    duration: motion(context, 600),
                    curve: curve,
                    style: style,
                    child: Text(shown[i] ?? w.text('text')),
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }
}

class _Shrink extends CustomPainter {
  _Shrink(this.now, this.goal, this.label, this.met);
  final double now, goal;
  final String label;
  final bool met;
  @override
  void paint(Canvas canvas, Size size) {
    drawWords(
      canvas,
      label,
      const Offset(0, 2),
      type(15, weight: FontWeight.w600),
      anchor: Alignment.topLeft,
    );
    final y = size.height - 12;
    final track = Paint()
      ..strokeWidth = 8
      ..strokeCap = StrokeCap.round;
    canvas.drawLine(
      Offset(4, y),
      Offset(size.width - 4, y),
      track..color = const Color(0x2effffff),
    );
    canvas.drawLine(
      Offset(4, y),
      Offset(4 + (size.width - 8) * now, y),
      track..color = met ? const Color(0xff8fe0b5) : const Color(0xffffa27a),
    );
    final x = 4 + (size.width - 8) * goal;
    canvas.drawCircle(Offset(x, y), 7, Paint()..color = Colors.white);
  }

  @override
  bool shouldRepaint(_Shrink old) =>
      old.now != now || old.goal != goal || old.label != label;
}
