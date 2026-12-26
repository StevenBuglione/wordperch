import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/same_books.dart';
import '../i18n/language.dart';
import '../market/live.dart';
import '../market/parts.dart';
import '../server/settings_list.dart';
import '../settings/heading.dart';
import 'common.dart';
import 'match_cover.dart';
import 'same_book.dart';

const _small = Size(ListMeasure.tile, 40);

class SameBookRow extends StatelessWidget {
  const SameBookRow(this.books, this.one, this.live, {super.key});
  final SameBooks books;
  final WorkMatchesSuggestionsItem one;
  final LiveState<Untidy> live;

  Future<void> _ask(BuildContext context) async {
    final same = await openPreference<bool>(
      context,
      SameBookPage(
        books.api,
        one.a,
        one.b,
        why: sameBookWhy(context.words, one),
      ),
    );
    if (same == null) return;
    await live.change(() async {
      await books.decide(one.a, one.b, same: same);
      return books.untidy();
    });
  }

  @override
  Widget build(BuildContext context) => SettingsLine(
    one.a.title,
    detail: sameBookKinds(context.words, one),
    leading: MatchCover(books.api, one.a, _small),
    open: live.changing ? null : () => unawaited(_ask(context)),
  );
}

class SameBookLinked extends StatelessWidget {
  const SameBookLinked(this.books, this.one, this.live, {super.key});
  final SameBooks books;
  final WorkMatchesLinksItem one;
  final LiveState<Untidy> live;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return SettingsLine(
      one.title,
      detail: one.joined == one.library
          ? w.tidyInOne(one.library)
          : w.tidyInBoth(one.joined, one.library),
      leading: MatchCover(
        books.api,
        MatchBook(work: one.work, title: one.title, library: one.library),
        _small,
      ),
      trailing: MarketCapsule(
        w.tidySeparate,
        live.changing
            ? null
            : () => unawaited(
                live.change(() async {
                  await books.separate(one);
                  return books.untidy();
                }),
              ),
        about: one.title,
        fill: Tones.of(context).ink.withValues(alpha: .1),
      ),
    );
  }
}

class SameBookDone extends StatelessWidget {
  const SameBookDone(this.books, this.one, this.live, {super.key});
  final SameBooks books;
  final WorkMatchesDecisionsItem one;
  final LiveState<Untidy> live;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final other = one.b.title == one.a.title ? null : one.b.title;
    return SettingsLine(
      one.a.title,
      detail: switch (one.decision) {
        WorkMatchesDecisionsItemDecision.same =>
          other == null ? w.tidyJoinedSame : w.tidyJoined(other),
        WorkMatchesDecisionsItemDecision.different =>
          other == null ? w.tidyKeptApartSame : w.tidyKeptApart(other),
      },
      leading: MatchCover(books.api, one.a, _small),
      trailing: MarketCapsule(
        w.tidyUndo,
        live.changing
            ? null
            : () => unawaited(
                live.change(() async {
                  await books.undo(one);
                  return books.untidy();
                }),
              ),
        about: one.a.title,
        fill: Tones.of(context).ink.withValues(alpha: .1),
      ),
    );
  }
}
