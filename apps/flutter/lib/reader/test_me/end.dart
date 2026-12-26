import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/catch_up.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/test_me/flight.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'lit_words.dart';
import 'plan.dart';
import 'run.dart';
import 'staged.dart';
import 'verdict.dart';
import 'words.dart';

class TestEnd extends StatelessWidget {
  const TestEnd(this.run, this.reading, {this.go, super.key});
  final TestRun run;
  final ScrollController reading;
  final ValueChanged<BookLine>? go;

  @override
  Widget build(BuildContext context) {
    final sizes = LineSizes.of(context), words = context.words;
    final safe = MediaQuery.paddingOf(context);
    final edge = math.max(sizes.edge, safe.left);
    return Padding(
      padding: EdgeInsets.fromLTRB(
        edge,
        safe.top + sizes.head,
        math.max(sizes.edge, safe.right),
        safe.bottom + sizes.foot,
      ),
      child: StagedScroll(
        reading,
        children: [
          Verdict(
            run.again.isEmpty ? words.testMeClear : words.testMeWorth,
            title: type(
              sizes.verdict,
              weight: FontWeight.w700,
              color: Tones.of(context).ink,
              tracking: sizes.verdict * -.03,
              height: 1.1,
              optical: true,
            ),
            note: type(sizes.also, color: Tones.of(context).ink),
          ),
          SizedBox(height: sizes.passage * 1.4),
          for (final item in run.again) _again(context, sizes, item),
        ],
      ),
    );
  }

  Widget _again(BuildContext context, LineSizes sizes, CatchUpItem item) {
    final words = TestWords(context.words);
    final from = item.from, go = this.go, ink = Tones.of(context).ink;
    final quote = from.words.contains(item.words);
    final opens = go != null && from.href.isNotEmpty;
    final where =
        words.where(run.round, from) ?? (opens ? words.words.testMeSee : null);
    final face = Container(
      constraints: BoxConstraints(maxWidth: sizes.passage * 30),
      padding: EdgeInsets.only(bottom: sizes.passage * 1.4),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            quote ? words.quoted(item.words) : item.words,
            style: quote
                ? LineFlight.large(sizes.passage * 1.18, ink)
                : type(
                    sizes.passage * 1.05,
                    weight: FontWeight.w600,
                    color: ink,
                    tracking: -.6,
                    height: 1.2,
                    optical: true,
                  ),
          ),
          if (where != null)
            Padding(
              padding: const EdgeInsets.only(top: 8),
              child: Row(
                spacing: 3,
                children: [
                  Flexible(
                    child: Text(where, style: whereStyle(context, sizes)),
                  ),
                  if (opens)
                    WpGlyph(
                      Icons.chevron_right,
                      size: whereStyle(context, sizes).fontSize! * 1.05,
                      color: ink.withValues(alpha: .6),
                    ),
                ],
              ),
            ),
        ],
      ),
    );
    if (!opens) return face;
    return LitWords(
      [item.words, ?where].join(', '),
      () => go(from),
      builder: (context, {required lit}) => GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: televisionOf(context) ? null : () => go(from),
        child: AnimatedOpacity(
          opacity: lit || !televisionOf(context) ? 1 : .74,
          duration: motion(context, 180),
          child: face,
        ),
      ),
    );
  }
}
