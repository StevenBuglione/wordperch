import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/test_me/book_look.dart';
import '../../ui/wp_glyph.dart';

const paperInk = Color(0xff211b14);

class PaperColors {
  const PaperColors._(this.page, this.shade);
  final Color page, shade;
  static PaperColors of(BuildContext context) =>
      Tones.of(context) == Tones.paper
      ? const PaperColors._(Color(0xfffffcf5), Color(0xffefe7d8))
      : const PaperColors._(Color(0xfff0e6d3), Color(0xffd3c4aa));
}

class LitPassage extends StatelessWidget {
  const LitPassage(
    this.passage, {
    required this.lit,
    required this.shown,
    this.size = 21,
    this.ink = paperInk,
    this.rest = .56,
    this.landed = true,
    this.flies = false,
    this.near = 1,
    super.key,
  });
  final String passage;
  final List<String> lit;
  final double shown, size, rest, near;
  final Color ink;
  final bool landed, flies;

  @override
  Widget build(BuildContext context) {
    final marks = [
      for (final phrase in lit)
        if (passage.indexOf(phrase) case final at when at >= 0)
          (at, at + phrase.length),
    ]..sort((a, b) => a.$1.compareTo(b.$1));
    final whole = marks.fold(0, (sum, m) => sum + m.$2 - m.$1);
    final spans = <TextSpan>[];
    var at = 0, before = 0;
    TextSpan plain(String words) => TextSpan(
      text: words,
      style: TextStyle(
        color: ink.withValues(
          alpha: flies
              ? (.34 + (rest - .34) * shown) *
                    (.12 + .88 * ((near - .45) / .5).clamp(0.0, 1.0))
              : 1 - (1 - rest) * shown,
        ),
      ),
    );
    for (final (from, to) in marks) {
      if (from > at) spans.add(plain(passage.substring(at, from)));
      for (final word in RegExp(
        r'\S+\s*',
      ).allMatches(passage.substring(from, to))) {
        final through = (before + word.start) / whole;
        final here = ((shown * 1.5 - through) / .5).clamp(0.0, 1.0);
        spans.add(
          TextSpan(
            text: word[0],
            style: TextStyle(
              color: landed ? ink : ink.withValues(alpha: 0),
              shadows: [
                Shadow(
                  color: const Color(0xffffdf9a).withValues(alpha: .9 * here),
                  blurRadius: 16,
                ),
              ],
            ),
          ),
        );
      }
      before += to - from;
      at = to;
    }
    spans.add(plain(passage.substring(at)));
    return Text.rich(
      TextSpan(
        style: type(size, book: true, color: ink, height: 1.46, optical: true),
        children: spans,
      ),
    );
  }
}

class PagePlan {
  const PagePlan(
    this.top,
    this.left,
    this.width,
    this.cut, {
    required this.whole,
  });
  final double top, left, width, cut;
  final bool whole;
  static const head = 28.0, tail = 130.0, inset = 28.0, foot = 58.0;

  factory PagePlan.of(
    BuildContext context,
    Size size,
    String passage, {
    double top = 252,
    double text = 21,
    double more = 0,
    double least = .6,
  }) {
    const left = 20.0;
    final width = size.width - left * 2;
    final painter = TextPainter(
      text: TextSpan(
        text: passage,
        style: type(text, book: true, height: 1.46, optical: true),
      ),
      textDirection: TextDirection.ltr,
      textScaler: MediaQuery.textScalerOf(context),
    )..layout(maxWidth: width - inset * 2);
    final high = head + painter.height + foot + more;
    painter.dispose();
    return PagePlan(
      top,
      left,
      width,
      (top + high).clamp(size.height * least, size.height - 132),
      whole: top + high <= size.height - 132,
    );
  }

  double get shown => cut - top;
}

class PaperPage extends StatelessWidget {
  const PaperPage(
    this.plan, {
    required this.child,
    this.folio,
    this.open,
    super.key,
  });
  final PagePlan plan;
  final Widget child;
  final String? folio;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final paper = PaperColors.of(context);
    return Container(
      height: plan.shown + PagePlan.tail,
      padding: const EdgeInsets.only(bottom: PagePlan.tail),
      decoration: BoxDecoration(
        borderRadius: const BorderRadius.horizontal(
          left: Radius.circular(3),
          right: Radius.circular(8),
        ),
        gradient: LinearGradient(
          colors: [
            Color.lerp(paper.shade, Colors.black, .22)!,
            paper.shade,
            paper.page,
            paper.page,
          ],
          stops: const [0, .035, .2, 1],
        ),
        boxShadow: const [
          BoxShadow(
            color: Color(0x6b000000),
            blurRadius: 40,
            offset: Offset(0, 16),
          ),
        ],
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Expanded(
            child: SingleChildScrollView(
              padding: const EdgeInsets.fromLTRB(
                PagePlan.inset,
                PagePlan.head,
                PagePlan.inset,
                0,
              ),
              child: child,
            ),
          ),
          if (folio case final folio?)
            Align(
              alignment: AlignmentDirectional.centerEnd,
              child: Press(
                folio,
                open ?? () {},
                feel: true,
                Padding(
                  padding: const EdgeInsets.fromLTRB(20, 10, 24, 12),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Text(
                        folio,
                        style: type(
                          15,
                          weight: FontWeight.w500,
                          color: paperInk.withValues(alpha: .68),
                          tracking: -.2,
                        ),
                      ),
                      const SizedBox(width: 3),
                      WpGlyph(
                        Icons.chevron_right,
                        size: 15,
                        color: paperInk.withValues(alpha: .5),
                      ),
                    ],
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class PageLabel extends StatelessWidget {
  const PageLabel(this.look, this.words, {super.key});
  final BookLook look;
  final String words;

  @override
  Widget build(BuildContext context) => SizedBox(
    height: 96,
    child: PaperTab(
      look,
      shade: 1,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(18, 11, 18, 0),
        child: MediaQuery.withClampedTextScaling(
          maxScaleFactor: 1.2,
          child: Text(
            words,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: type(
              19,
              weight: FontWeight.w700,
              color: paperInk,
              tracking: -.5,
            ),
          ),
        ),
      ),
    ),
  );
}

class PaperTab extends StatelessWidget {
  const PaperTab(
    this.look, {
    required this.shade,
    required this.child,
    this.align = Alignment.topCenter,
    this.hug = false,
    super.key,
  });
  final BookLook look;
  final int shade;
  final Widget child;
  final Alignment align;
  final bool hug;

  static Color colorOf(BuildContext context, int shade) => Color.lerp(
    PaperColors.of(context).page,
    const Color(0xffb39b74),
    const [.13, .03, .2, .09][shade % 4],
  )!;

  @override
  Widget build(BuildContext context) {
    final color = colorOf(context, shade);
    return DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(5),
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            Color.lerp(color, Colors.white, .22)!,
            color,
            Color.lerp(color, Colors.black, .1)!,
          ],
          stops: const [0, .25, 1],
        ),
        boxShadow: const [
          BoxShadow(
            color: Color(0x59000000),
            blurRadius: 12,
            offset: Offset(0, 4),
          ),
        ],
      ),
      child: hug ? child : Align(alignment: align, child: child),
    );
  }
}

class StageButton extends StatelessWidget {
  const StageButton(this.label, this.run, {this.strong = false, super.key});
  final String label;
  final VoidCallback run;
  final bool strong;

  @override
  Widget build(BuildContext context) {
    final paper = Tones.of(context) == Tones.paper;
    final words = ConstrainedBox(
      constraints: const BoxConstraints(minHeight: 50, minWidth: 136),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 28, vertical: 10),
        child: Center(
          widthFactor: 1,
          heightFactor: 1,
          child: MediaQuery.withClampedTextScaling(
            maxScaleFactor: 1.5,
            child: Text(
              label,
              maxLines: 1,
              style: type(
                17,
                weight: FontWeight.w600,
                color: strong
                    ? (paper ? Colors.white : Colors.black)
                    : Tones.of(context).ink,
                tracking: -.3,
              ),
            ),
          ),
        ),
      ),
    );
    return Press(
      label,
      run,
      feel: true,
      strong
          ? DecoratedBox(
              decoration: BoxDecoration(
                color: paper ? const Color(0xff1d1b18) : Colors.white,
                borderRadius: BorderRadius.circular(40),
              ),
              child: words,
            )
          : GlassSurface(child: words),
    );
  }
}

class StageClose extends StatelessWidget {
  const StageClose(this.run, {super.key});
  final VoidCallback run;
  @override
  Widget build(BuildContext context) => Press(
    'Close',
    run,
    feel: true,
    GlassSurface(
      child: SizedBox.square(
        dimension: 44,
        child: Center(
          child: WpGlyph(Icons.close, size: 20, color: Tones.of(context).ink),
        ),
      ),
    ),
  );
}

class Verdict extends StatelessWidget {
  const Verdict({required this.right, required this.also, super.key});
  final bool right;
  final String also;

  @override
  Widget build(BuildContext context) => Semantics(
    liveRegion: true,
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(
          right ? 'That’s it' : 'Not quite',
          style: type(
            34,
            weight: FontWeight.w700,
            color: Tones.of(context).ink,
            tracking: -1,
            height: 1.1,
            optical: true,
          ),
        ),
        if (also.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(top: 5),
            child: Text(
              also,
              style: type(
                17,
                color: Tones.of(context).ink.withValues(alpha: .72),
                tracking: -.3,
              ),
            ),
          ),
      ],
    ),
  );
}
