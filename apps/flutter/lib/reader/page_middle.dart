import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'components.dart';
import 'corners/capsule.dart';
import 'i18n/language.dart';
import 'reading_session.dart';

export 'page_scrubber.dart' show PageScrubber;

class PagePlace extends StatelessWidget {
  const PagePlace(this.r, {super.key});
  final ReadingSession r;

  Future<void> _back(BuildContext context) async {
    try {
      await r.numbered.goBack();
    } on Object catch (e) {
      if (context.mounted) toast(context, humanError(e));
    }
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: r.numbered,
    builder: (context, _) {
      final pages = r.numbered, words = context.words;
      final numbers = pages.numbers, number = pages.number;
      if (numbers == null || number == null || pages.ending) {
        return const SizedBox.shrink();
      }
      if (pages.cameFrom case final from?) {
        return QuietCapsule(
          words.readerPageBack(numbers.numberOf(from)),
          tap: () => unawaited(_back(context)),
        );
      }
      return QuietCapsule(
        numbers.exact
            ? words.readerPagePlace(number, numbers.shownTotal)
            : words.readerPageAbout(number, numbers.shownTotal),
        tap: pages.scrub,
      );
    },
  );
}
