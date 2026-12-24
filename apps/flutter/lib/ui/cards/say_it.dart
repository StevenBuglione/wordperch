import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'recap.dart';
import 'shell.dart';

const _tones = {
  'thought': (Color(0xffffd27a), Icons.lightbulb_rounded, 'Thought'),
  'question': (Color(0xffd3b0ff), Icons.help_rounded, 'Question'),
  'passage': (Color(0xff8fd6ff), Icons.menu_book_rounded, 'Passage'),
};

class SayItSort extends StatefulWidget {
  const SayItSort({required this.pieces, required this.kept, super.key});
  final List<Fields> pieces;
  final ValueChanged<int> kept;
  @override
  State<SayItSort> createState() => _SayItSortState();
}

class _SayItSortState extends State<SayItSort> {
  int heard = 0;
  bool sorted = false;
  final choice = <int, bool>{};
  final slide = <int, double>{};
  Timer? timer;

  @override
  void initState() {
    super.initState();
    timer = Timer.periodic(const Duration(milliseconds: 1500), (_) {
      if (heard >= widget.pieces.length) {
        timer?.cancel();
        sort();
      } else {
        setState(() => heard++);
      }
    });
  }

  void sort() {
    timer?.cancel();
    if (!mounted || sorted) return;
    Haptics.commit();
    setState(() {
      heard = widget.pieces.length;
      sorted = true;
    });
  }

  void decide(int i, bool keep) {
    Haptics.press();
    setState(() {
      choice[i] = keep;
      slide[i] = 0;
    });
    widget.kept(choice.values.where((k) => k).length);
  }

  @override
  void dispose() {
    timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final done = choice.length == widget.pieces.length;
      final kept = choice.values.where((k) => k).length;
      final gap = (box.maxHeight - 96) / widget.pieces.length;
      return Stack(
        children: [
          Positioned(
            left: 0,
            right: 0,
            bottom: 0,
            height: 170,
            child: Follow(
              sorted ? 0 : 1,
              (context, loud) => Ambient(
                seconds: 4,
                builder: (context, turn, _) => CustomPaint(
                  painter: _Voice(turn, loud, BookTint.of(context)),
                ),
              ),
            ),
          ),
          for (var i = 0; i < widget.pieces.length; i++)
            AnimatedPositioned(
              duration: motion(context, 760 + i * 70),
              curve: const Cubic(.2, 1.06, .3, 1),
              left: sorted ? 16 : 24,
              right: sorted ? 16 : 24,
              top: sorted ? 10 + i * gap : 14 + i * 66.0,
              height: sorted ? math.min(gap - 9, 92) : 62,
              child: AnimatedOpacity(
                duration: motion(context, 500),
                opacity: i < heard
                    ? choice[i] == false
                          ? .28
                          : 1
                    : 0,
                child: _piece(i),
              ),
            ),
          Positioned(
            left: 0,
            right: 0,
            bottom: 18,
            child: Center(
              child: AnimatedSwitcher(
                duration: motion(context, 300),
                child: sorted
                    ? Text(
                        done
                            ? '$kept kept in your notes'
                            : 'Swipe right to keep, left to let go',
                        key: ValueKey(done),
                        style: type(
                          done ? 19 : 15,
                          weight: done ? FontWeight.w700 : FontWeight.w400,
                          color: done ? Colors.white : cardQuiet,
                        ),
                      )
                    : SizedBox(
                        width: 190,
                        child: BigButton('That’s all', sort),
                      ),
              ),
            ),
          ),
        ],
      );
    },
  );

  Widget _piece(int i) {
    final f = widget.pieces[i];
    final (color, icon, name) = _tones[f.text('kind')] ?? _tones['thought']!;
    final dx = slide[i] ?? 0;
    final settled = choice[i];
    final words = Text(
      f.text(sorted ? 'text' : 'said'),
      maxLines: sorted ? 2 : 3,
      overflow: TextOverflow.ellipsis,
      style: type(
        sorted ? 17 : 21,
        book: true,
        weight: FontWeight.w500,
        color: Colors.white,
        height: 1.22,
      ),
    );
    if (!sorted) return Align(alignment: Alignment.centerLeft, child: words);
    return GestureDetector(
      onHorizontalDragUpdate: (d) =>
          setState(() => slide[i] = (slide[i] ?? 0) + d.delta.dx),
      onHorizontalDragEnd: (_) {
        if (dx.abs() > 60) {
          decide(i, dx > 0);
        } else {
          setState(() => slide[i] = 0);
        }
      },
      child: Transform.translate(
        offset: Offset(dx, 0),
        child: Container(
          padding: const EdgeInsets.only(left: 14, right: 4),
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(22),
            gradient: LinearGradient(
              colors: [
                color.withValues(alpha: settled == true ? .42 : .22),
                color.withValues(alpha: .06),
              ],
            ),
          ),
          child: Row(
            children: [
              WpGlyph(icon, size: 22, color: color),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  mainAxisAlignment: MainAxisAlignment.center,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      name,
                      style: type(
                        12.5,
                        weight: FontWeight.w600,
                        color: color,
                        height: 1.2,
                      ),
                    ),
                    Flexible(child: words),
                  ],
                ),
              ),
              if (settled == null) ...[
                IconButton(
                  tooltip: 'Let go',
                  onPressed: () => decide(i, false),
                  icon: const WpGlyph(
                    Icons.close_rounded,
                    size: 21,
                    color: cardQuiet,
                  ),
                ),
                IconButton(
                  tooltip: 'Keep',
                  onPressed: () => decide(i, true),
                  icon: WpGlyph(Icons.check_rounded, size: 23, color: color),
                ),
              ] else
                Padding(
                  padding: const EdgeInsets.all(14),
                  child: WpGlyph(
                    settled ? Icons.check_circle_rounded : Icons.remove_rounded,
                    size: 22,
                    color: settled ? color : cardQuiet,
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Voice extends CustomPainter {
  _Voice(this.turn, this.loud, this.tint);
  final double turn, loud;
  final BookTint tint;
  @override
  void paint(Canvas canvas, Size size) {
    if (loud < .01) return;
    for (var band = 0; band < 4; band++) {
      final path = Path();
      for (var x = 0.0; x <= size.width; x += 4) {
        final u = x / size.width;
        final envelope = math.pow(math.sin(u * math.pi), 2);
        final y =
            size.height * .38 +
            math.sin(u * (9 + band * 3) + turn * math.pi * 2 * (band + 1)) *
                (30 - band * 5) *
                envelope *
                (.6 + .4 * math.sin(turn * math.pi * 14 + band)) *
                loud;
        x == 0 ? path.moveTo(x, y) : path.lineTo(x, y);
      }
      canvas.drawPath(
        path,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 3.2 - band * .6
          ..color = Color.lerp(
            tint.accent,
            Colors.white,
            band * .24,
          )!.withValues(alpha: (.95 - band * .2) * loud),
      );
    }
  }

  @override
  bool shouldRepaint(_Voice old) => old.turn != turn || old.loud != loud;
}
