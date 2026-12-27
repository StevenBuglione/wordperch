import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'jacket.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'page.dart';
import 'recap.dart';

class DailyMix extends StatefulWidget {
  const DailyMix({required this.moments, required this.done, super.key});
  final List<Fields> moments;
  final VoidCallback done;
  @override
  State<DailyMix> createState() => _DailyMixState();
}

class _DailyMixState extends State<DailyMix> {
  final pages = PageController();
  final open = <int>{};
  int at = 0;

  @override
  void dispose() {
    pages.dispose();
    super.dispose();
  }

  void on() {
    if (!open.contains(at)) {
      Haptics.press();
      setState(() => open.add(at));
    } else if (at < widget.moments.length - 1) {
      unawaited(
        pages.glideToPage(
          at + 1,
          motion(context, 620),
          along: const Cubic(.3, .9, .2, 1),
        ),
      );
    } else {
      widget.done();
    }
  }

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    final last = at == widget.moments.length - 1;
    return Stack(
      fit: StackFit.expand,
      children: [
        AnimatedSwitcher(
          duration: motion(context, 900),
          child: BookSky(widget.moments[at].text('cover'), key: ValueKey(at)),
        ),
        PageView.builder(
          controller: pages,
          onPageChanged: (i) {
            Haptics.selection();
            setState(() => at = i);
          },
          itemCount: widget.moments.length,
          itemBuilder: (context, i) =>
              _moment(widget.moments[i], open.contains(i)),
        ),
        Positioned(
          top: safe.top + 24,
          right: 24,
          child: Row(
            spacing: 6,
            children: [
              for (var i = 0; i < widget.moments.length; i++)
                AnimatedContainer(
                  duration: motion(context, 360),
                  curve: curve,
                  width: i == at ? 24 : 7,
                  height: 7,
                  decoration: BoxDecoration(
                    color: i <= at ? Colors.white : const Color(0x55ffffff),
                    borderRadius: BorderRadius.circular(4),
                  ),
                ),
            ],
          ),
        ),
        Positioned(
          left: 24,
          right: 24,
          bottom: safe.bottom + 14,
          child: BigButton(
            !open.contains(at)
                ? widget.moments[at].text('ask', 'Show me the word')
                : last
                ? 'Done for today'
                : 'Next',
            on,
            quiet: open.contains(at) && !last,
          ),
        ),
      ],
    );
  }

  Widget _moment(Fields f, bool shown) {
    final safe = MediaQuery.paddingOf(context);
    final second = f.text('second');
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTap: on,
      child: Padding(
        padding: EdgeInsets.fromLTRB(28, safe.top + 84, 28, safe.bottom + 90),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SizedBox(
              height: 236,
              child: Row(
                spacing: 20,
                children: [
                  Jacket(f.text('cover'), width: 150),
                  if (second.isNotEmpty)
                    Follow(
                      shown ? 1 : 0,
                      ms: 1000,
                      (context, t) => Transform.translate(
                        offset: Offset(120 * (1 - t), 0),
                        child: Opacity(
                          opacity: t.clamp(0, 1),
                          child: Jacket(second, width: 150),
                        ),
                      ),
                    ),
                ],
              ),
            ),
            const SizedBox(height: 34),
            Follow(
              shown ? 1 : 0,
              ms: 1300,
              ease: Curves.easeOutCubic,
              (context, t) => _Cloze(
                f.text('text'),
                f.words('hide'),
                t,
                key: ValueKey(f.text('text')),
              ),
            ),
            const SizedBox(height: 18),
            Text(
              f.text('source'),
              style: type(15, color: const Color(0xffcfc8cc)),
            ),
          ],
        ),
      ),
    );
  }
}

class _Cloze extends StatelessWidget {
  const _Cloze(this.words, this.hidden, this.t, {super.key});
  final String words;
  final List<String> hidden;
  final double t;
  @override
  Widget build(BuildContext context) {
    final style = type(35, book: true, weight: FontWeight.w500, optical: true);
    return Text.rich(
      TextSpan(
        style: style,
        children: [
          for (final word in words.split(' '))
            if (hidden.any(word.contains))
              WidgetSpan(
                alignment: PlaceholderAlignment.baseline,
                baseline: TextBaseline.alphabetic,
                child: CustomPaint(
                  painter: _Mist(t),
                  child: Opacity(
                    opacity: Curves.easeIn.transform(t.clamp(0, 1)),
                    child: Text('$word ', style: style),
                  ),
                ),
              )
            else
              TextSpan(text: '$word '),
        ],
      ),
    );
  }
}

class _Mist extends CustomPainter {
  _Mist(this.t);
  final double t;
  @override
  void paint(Canvas canvas, Size size) {
    final n = (size.width / 1.7).round();
    for (var i = 0; i < n; i++) {
      final u = i / n;
      final home = Offset(
        u * (size.width - 8),
        size.height * (.4 + .32 * math.sin(i * i * 1.37)),
      );
      final p = home + Offset(math.cos(i * 1.9), math.sin(i * 3.1)) * 26 * t;
      canvas.drawCircle(
        p,
        3.2 * (1 - t * .5),
        glowPaint(const Color(0xffffe2b8), 2.5, .75 * (1 - t)),
      );
    }
  }

  @override
  bool shouldRepaint(_Mist old) => old.t != t;
}
