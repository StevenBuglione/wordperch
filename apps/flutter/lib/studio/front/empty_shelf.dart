import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/i18n/language.dart';
import 'pieces.dart';

class EmptyShelf extends StatelessWidget {
  const EmptyShelf({this.admin = true, this.note, super.key});
  final String? note;
  final bool admin;

  @override
  Widget build(BuildContext context) {
    final line = Tones.of(context).ink.withValues(alpha: .22);
    final words = context.words;
    return Column(
      children: [
        gap(largeText(context) ? 40 : 150),
        Row(
          mainAxisAlignment: MainAxisAlignment.center,
          crossAxisAlignment: CrossAxisAlignment.end,
          spacing: 12,
          children: [
            for (final (width, height) in const [
              (62.0, 94.0),
              (82.0, 126.0),
              (70.0, 104.0),
            ])
              Container(
                width: width,
                height: height,
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(4),
                  border: Border.all(color: line, width: 1.2),
                ),
              ),
          ],
        ),
        Container(width: 262, height: 1.2, color: line),
        gap(28),
        text(
          words.libraryNoBooks,
          28,
          weight: FontWeight.w700,
          tracking: -.8,
          align: TextAlign.center,
        ),
        gap(6),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 44),
          child: text(
            note ?? (admin ? words.libraryAddBooksNote : words.accessNoBooks),
            17,
            align: TextAlign.center,
            color: quiet(context),
            tracking: -.3,
          ),
        ),
        if (admin) ...[
          gap(24),
          ResumeButton(words.libraryAddBooks, icon: null),
        ],
      ],
    );
  }
}
