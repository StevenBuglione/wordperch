import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'mind_kit.dart';
import 'models.dart';
import 'recap.dart';

class EssaySheet extends StatelessWidget {
  const EssaySheet({
    required this.title,
    required this.claims,
    required this.total,
    required this.question,
    required this.answers,
    required this.answer,
    super.key,
  });
  final String title, question;
  final List<Fields> claims;
  final int total;
  final List<String> answers;
  final ValueChanged<int> answer;

  @override
  Widget build(BuildContext context) => SingleChildScrollView(
    padding: const EdgeInsets.fromLTRB(22, 16, 22, 20),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Paper(
          radius: 8,
          lift: 1.7,
          padding: const EdgeInsets.fromLTRB(22, 22, 22, 20),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              AnimatedSwitcher(
                duration: motion(context, 600),
                child: Align(
                  key: ValueKey(title),
                  alignment: Alignment.centerLeft,
                  child: Text(
                    title,
                    style: type(
                      25,
                      book: true,
                      weight: FontWeight.w600,
                      color: inkBrown,
                      height: 1.12,
                      optical: true,
                    ),
                  ),
                ),
              ),
              const SizedBox(height: 14),
              for (var i = 0; i < total; i++) _line(context, i),
            ],
          ),
        ),
        const SizedBox(height: 24),
        if (question.isNotEmpty) ...[
          Reveal(
            question,
            key: ValueKey(question),
            style: type(
              23,
              weight: FontWeight.w700,
              tracking: -.5,
              height: 1.18,
            ),
          ),
          const SizedBox(height: 14),
          for (final (i, words) in answers.indexed)
            Padding(
              key: ValueKey('$question$i'),
              padding: const EdgeInsets.only(bottom: 9),
              child: Semantics(
                button: true,
                child: GestureDetector(
                  onTap: () {
                    Haptics.press();
                    answer(i);
                  },
                  child: Container(
                    padding: const EdgeInsets.fromLTRB(18, 13, 18, 14),
                    decoration: BoxDecoration(
                      color: const Color(0x24ffffff),
                      borderRadius: BorderRadius.circular(22),
                    ),
                    child: Text(words, style: type(16.5, height: 1.3)),
                  ),
                ),
              ),
            ),
        ],
      ],
    ),
  );

  Widget _line(BuildContext context, int i) {
    final claim = claims.elementAtOrNull(i);
    final here = claim != null;
    return Follow(
      here ? 1 : 0,
      ms: 1100,
      (context, t) => Container(
        constraints: const BoxConstraints(minHeight: 44),
        padding: const EdgeInsets.symmetric(vertical: 7),
        child: Stack(
          children: [
            Opacity(
              opacity: (1 - t * 1.6).clamp(0, 1),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 9,
                children: [
                  for (final width in [1.0, .62 + (i * 7 % 3) * .1])
                    FractionallySizedBox(
                      widthFactor: width,
                      child: Container(
                        height: 7,
                        decoration: BoxDecoration(
                          color: const Color(0x1f2a1d15),
                          borderRadius: BorderRadius.circular(4),
                        ),
                      ),
                    ),
                ],
              ),
            ),
            if (here)
              ClipRect(
                child: Align(
                  alignment: Alignment.topLeft,
                  widthFactor: 1,
                  child: ShaderMask(
                    blendMode: BlendMode.dstIn,
                    shaderCallback: (r) => LinearGradient(
                      colors: const [Colors.white, Color(0x00ffffff)],
                      stops: [t.clamp(0, 1), (t + .12).clamp(0, 1.12)],
                    ).createShader(r),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      spacing: 3,
                      children: [
                        Text(
                          claim.text('text'),
                          style: type(
                            17.5,
                            book: true,
                            weight: FontWeight.w500,
                            color: inkBrown,
                            height: 1.28,
                          ),
                        ),
                        Row(
                          spacing: 5,
                          children: [
                            const WpGlyph(
                              Icons.link_rounded,
                              size: 15,
                              color: Color(0xffb14a34),
                            ),
                            Text(
                              claim.text('page'),
                              style: type(
                                13,
                                weight: FontWeight.w600,
                                color: const Color(0xffb14a34),
                              ),
                            ),
                          ],
                        ),
                      ],
                    ),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}
