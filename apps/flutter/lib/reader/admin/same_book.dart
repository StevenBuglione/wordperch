import 'package:material_ui/material_ui.dart';

import '../../data/same_books.dart';
import '../../ui/unbroken.dart';
import '../../ui/worded_end.dart';
import '../i18n/language.dart';
import '../server/list_action.dart';
import '../server/settings_list.dart';
import '../settings/heading.dart';
import 'common.dart';
import 'match_cover.dart';
import 'phone_style.dart';
import 'tidy_words.dart';

String sameBookWhy(ReaderStrings w, WorkMatchesSuggestionsItem one) =>
    switch (one.reason) {
      WorkMatchesSuggestionsItemReason.file => w.tidyWhyFile,
      WorkMatchesSuggestionsItemReason.isbn => w.tidyWhyIsbn,
      WorkMatchesSuggestionsItemReason.titleAndAuthor => w.tidyWhyTitleAuthor,
      WorkMatchesSuggestionsItemReason.title => w.tidyWhyTitle,
    };

String sameBookKinds(ReaderStrings w, WorkMatchesSuggestionsItem one) => {
  for (final book in [one.a, one.b]) _kind(w, book),
}.join(' · ');

String _kind(ReaderStrings w, MatchBook book) => [
  book.recording ?? false ? w.libraryAudiobook : w.tidyText,
  if (book.library.isNotEmpty) book.library,
].join(', ');

class SameBookPage extends StatelessWidget {
  const SameBookPage(
    this.api,
    this.a,
    this.b, {
    this.why,
    this.asked = true,
    super.key,
  });
  final Api api;
  final MatchBook a, b;
  final Worded? why;
  final bool asked;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final heard = (a.recording ?? false) != (b.recording ?? false);
    final (first, second) = a.recording ?? false ? (b, a) : (a, b);
    return PhoneOwnerStyle(
      child: PhoneSettingsPage(w.tidySameBook, [
        if (why case final why?) TidyAside(why(w)),
        Padding(
          padding: const EdgeInsets.fromLTRB(8, 4, 8, 28),
          child: LayoutBuilder(
            builder: (context, room) {
              final width = ((room.maxWidth - 20) / 2).clamp(0.0, 210.0);
              final slot = Size(width, width * 1.45);
              return Row(
                mainAxisAlignment: MainAxisAlignment.spaceEvenly,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  for (final book in [first, second])
                    SizedBox(width: width, child: _Side(api, book, slot)),
                ],
              );
            },
          ),
        ),
        FilledButton(
          onPressed: () => Navigator.pop(context, true),
          child: Text(w.tidyOneBook),
        ),
        gap(12),
        TidyAside(heard ? w.tidyOneBookNote : w.tidyStays),
        if (asked)
          SettingsGroup([
            ListAction(
              w.tidyKeepApart,
              Icons.close,
              () => Navigator.pop(context, false),
            ),
          ]),
      ]),
    );
  }
}

class _Side extends StatelessWidget {
  const _Side(this.api, this.book, this.slot);
  final Api api;
  final MatchBook book;
  final Size slot;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    Widget line(String words, double size, Color color, {bool head = false}) =>
        Padding(
          padding: const EdgeInsets.only(top: 3),
          child: Unbroken.of(
            context,
            Text(
              words,
              textAlign: TextAlign.center,
              maxLines: stacksRows(context)
                  ? null
                  : head
                  ? 3
                  : 4,
              overflow: stacksRows(context) ? null : TextOverflow.ellipsis,
              style: type(
                size,
                height: 1.25,
                tracking: -.1,
                weight: head ? FontWeight.w600 : FontWeight.w400,
                color: color,
              ),
            ),
          ),
        );
    return MergeSemantics(
      child: Column(
        children: [
          MatchCover(api, book, slot),
          const SizedBox(height: 9),
          line(book.title, PhoneText.body.size, tones.ink, head: true),
          if (book.writers case final writers? when writers.isNotEmpty)
            line(writers.join(', '), PhoneText.second.size, tones.secondary),
          line(
            _kind(context.words, book),
            PhoneText.second.size,
            tones.secondary,
          ),
        ],
      ),
    );
  }
}
