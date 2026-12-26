import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../i18n/language.dart';
import 'heard_book.dart';
import 'heard_words.dart';

class HeardRefused extends StatelessWidget {
  const HeardRefused(this.book, this.reason, {super.key});
  final HeardBook book;
  final String reason;

  @override
  Widget build(BuildContext context) => SizedBox(
    width: double.infinity,
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(book.title, 20, weight: FontWeight.w700, tracking: -.4, lines: 2),
        if (book.credit(context.words) case final credit?) ...[
          gap(4),
          text(
            credit,
            15,
            tracking: -.2,
            color: Tones.of(context).ink.withValues(alpha: .77),
            lines: 2,
          ),
        ],
        gap(18),
        text(reason, 17, tracking: -.3, height: 1.35),
      ],
    ),
  );
}
