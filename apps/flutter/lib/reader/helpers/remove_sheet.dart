import 'package:material_ui/material_ui.dart';

import '../../data/helpers.dart';
import '../../kit.dart';
import '../admin/fixed_sheet.dart';
import '../front/parts.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'parts.dart';

enum RemoveAnswer { remove, pause }

Future<RemoveAnswer?> askToRemove(
  BuildContext context,
  LibrarySession session,
  Helper helper,
) => showFixedSheet<RemoveAnswer>(context, RemoveSheet(session, helper));

class RemoveSheet extends StatelessWidget {
  const RemoveSheet(this.session, this.helper, {super.key});
  final LibrarySession session;
  final Helper helper;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final picked = helper.card.press == null
        ? const <HelperBook>[]
        : helper.card.books;
    final forgets = switch (picked.length) {
      0 => null,
      1 => words.helpersForgetsOne,
      final count => words.helpersForgetsAll(count),
    };
    void answer(RemoveAnswer? answer) => Navigator.pop(context, answer);
    final pauses = helper.state == HelperState.on;
    return FixedSheet(
      words.helpersRemoveAsk(helper.name_),
      [
        gap(8),
        text(
          [words.helpersRemoveBooks, ?forgets].join(' '),
          PhoneText.body.size,
          height: 1.4,
          color: quiet(context),
        ),
        if (picked.isNotEmpty) ...[
          gap(22),
          ExcludeSemantics(
            child: Row(
              mainAxisAlignment: MainAxisAlignment.center,
              spacing: 12,
              children: [
                for (final book in picked.take(5))
                  Flexible(
                    child: FittedBox(
                      child: SeatedCover(
                        session,
                        coverOf(book),
                        84,
                        widest: 60,
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ],
        gap(10),
      ],
      main: pauses
          ? (
              label: words.helpersPauseInstead,
              run: () => answer(RemoveAnswer.pause),
            )
          : (
              label: words.helpersRemove,
              run: () => answer(RemoveAnswer.remove),
            ),
      danger: pauses
          ? (label: words.helpersRemove, run: () => answer(RemoveAnswer.remove))
          : null,
      second: (label: words.commonCancel, run: () => answer(null)),
    );
  }
}
