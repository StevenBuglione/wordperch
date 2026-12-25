import 'package:material_ui/material_ui.dart';

import '../../domain/tidy_up.dart';
import '../../ui/wp_symbol.dart';
import '../i18n/language.dart';
import '../server/live_tile.dart';
import 'common.dart';

Widget tidyTile(TidyAbout about) => switch (about) {
  TidyAbout.author => const PlainTile(WpSymbol.person, Color(0xff9b50ed)),
  TidyAbout.series => const PlainTile(WpSymbol.library, Color(0xffff8b12)),
};

String tidyAsk(ReaderStrings w, TidyAbout about) => switch (about) {
  TidyAbout.author => w.tidySameAuthor,
  TidyAbout.series => w.tidySameSeries,
};

String tidyNames(ReaderStrings w, TidySuggestion one) => one.otherNames.isEmpty
    ? one.kept.name_
    : w.tidyTwoNames(one.kept.name_, one.otherNames.join(' · '));

String tidyAlso(ReaderStrings w, TidySuggestion one) => one.otherNames.isEmpty
    ? w.tidyListedTwice
    : w.tidyAlsoWritten(one.otherNames.join(' · '));

String tidyWhy(ReaderStrings w, TidySuggestion one) {
  final why = _reason(w, one);
  return one.guess ? '$why ${w.tidyGuess}' : why;
}

String _reason(ReaderStrings w, TidySuggestion one) {
  if (one.reason(TidyReasonKind.source)?.source case final source?) {
    return w.tidyWhySource(source);
  }
  final sameAuthor = one.reason(TidyReasonKind.author) != null;
  if (one.reason(TidyReasonKind.fills)?.number case final number?) {
    return sameAuthor
        ? w.tidyWhyMissing('$number')
        : w.tidyWhyMissingOnly('$number');
  }
  if (one.reason(TidyReasonKind.turned) != null) return w.tidyWhyTurned;
  if (one.reason(TidyReasonKind.shortened) != null) return w.tidyWhyShortened;
  if (one.onlySpelling) return '${w.tidyOnlySpelling}.';
  return sameAuthor ? w.tidyWhyAuthor : w.tidyWhyName;
}

String tidyBooks(ReaderStrings w, String count, TidySide side) =>
    side.titles.isEmpty
    ? count
    : side.books > side.titles.length
    ? w.tidySomeBooks(count, side.titles.join(', '))
    : side.titles.join(', ');

String tidyStep(ReaderStrings w, TidyStep step) {
  final others = step.otherNames.join(' · ');
  return switch (step.outcome) {
    TidyOutcome.joined =>
      others.isEmpty ? w.tidyJoinedSame : w.tidyJoined(others),
    TidyOutcome.apart =>
      others.isEmpty ? w.tidyKeptApartSame : w.tidyKeptApart(others),
  };
}

class TidyAside extends StatelessWidget {
  const TidyAside(this.words, {super.key});
  final String words;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(20, 0, 20, 24),
    child: Text(
      words,
      style: type(
        15,
        height: 1.35,
        tracking: -.15,
        color: Tones.of(context).secondary,
      ),
    ),
  );
}
