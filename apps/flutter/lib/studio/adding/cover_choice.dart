import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../front/books.dart';
import '../front/jackets.dart';
import '../front/pieces.dart';
import 'details_page.dart';
import 'facts.dart';
import 'samples.dart';

Future<void> chooseCover(BuildContext context, BookFacts facts) =>
    smallSheet(context, CoverChoices(facts));

class CoverChoices extends StatelessWidget {
  const CoverChoices(this.facts, {super.key});
  final BookFacts facts;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      text('Cover', 22, weight: FontWeight.w700, tracking: -.55),
      gap(18),
      Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 16,
        children: [
          Expanded(child: PickedCover(facts.book, 'Open Library', on: true)),
          Expanded(child: PickedCover(crossingBare, 'Drawn by WordPerch')),
          const Expanded(child: SizedBox()),
        ],
      ),
      gap(22),
      const _Ways(),
    ],
  );
}

class _Ways extends StatelessWidget {
  const _Ways();

  @override
  Widget build(BuildContext context) => Column(
    children: [
      for (final (icon, label, note) in const [
        (Icons.image_outlined, 'Choose a picture', null),
        (
          Icons.auto_awesome_outlined,
          'Have one painted',
          'Uses your ChatGPT plan',
        ),
      ])
        Press(
          label,
          () {},
          Container(
            constraints: const BoxConstraints(minHeight: 56),
            decoration: BoxDecoration(
              border: Border(
                top: BorderSide(
                  width: .5,
                  color: Tones.of(context).ink.withValues(alpha: .16),
                ),
              ),
            ),
            child: Row(
              spacing: 13,
              children: [
                WpGlyph(icon, size: 21),
                Expanded(child: text(label, 17, tracking: -.35)),
                if (note != null) text(note, 13, color: quiet(context)),
                WpGlyph(Icons.chevron_right, size: 15, color: quiet(context)),
              ],
            ),
          ),
          radius: 10,
          grow: false,
        ),
    ],
  );
}

class PickedCover extends StatelessWidget {
  const PickedCover(
    this.book,
    this.from, {
    this.on = false,
    this.take,
    this.height = 153,
    super.key,
  });
  final FrontBook book;
  final String from;
  final bool on;
  final double height;
  final VoidCallback? take;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return Press(
      from,
      take ?? () {},
      Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Stack(
            children: [
              SeatedCover(book, height),
              if (on)
                Positioned(
                  right: 7,
                  bottom: 7,
                  child: Container(
                    width: 24,
                    height: 24,
                    decoration: BoxDecoration(
                      color: tones.ink,
                      shape: BoxShape.circle,
                      border: Border.all(color: tones.canvas, width: 1.5),
                    ),
                    child: WpGlyph(Icons.check, size: 14, color: tones.canvas),
                  ),
                ),
            ],
          ),
          if (from.isNotEmpty) ...[
            gap(8),
            text(from, 13, color: quiet(context), lines: 2),
          ],
        ],
      ),
      radius: 8,
      grow: false,
    );
  }
}
