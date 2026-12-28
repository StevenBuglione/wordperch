import '../book_parts.dart';
import '../i18n/language.dart';
import '../reading_session.dart';

typedef ChapterListing = ({
  String title,
  int section,
  int offset,
  int? minutes,
  bool current,
  bool done,
});

List<ChapterListing> chapterListings(ReaderStrings words, ReadingSession r) {
  final files = r.edition.chapters, printed = r.printed;
  if (printed != null) {
    final here = printed.at(r.section, r.offset);
    return [
      for (final one in printed.all)
        (
          title: one.title,
          section: one.from.section,
          offset: one.from.offset,
          minutes: switch (printed.between(one.from, one.to)) {
            final amount => r.look.pace.minutes(amount.words, amount.minutes),
          },
          current: one == here,
          done: r.chapters.finishedAt(one.from.section, one.from.offset),
        ),
    ];
  }
  final facts = {for (final part in r.sections) part['href']: part};
  final names = {
    for (final (i, name) in BookParts.named(words, r.sections).indexed)
      r.sections[i]['href']: name,
  };
  return [
    for (final (i, href) in files.indexed)
      (
        title: switch (facts[href]?['title']) {
          final String title when title.trim().isNotEmpty => title.trim(),
          _ => names[href] ?? words.readerPagePlace(i + 1, files.length),
        },
        section: i,
        offset: 0,
        minutes: r.look.pace.section(facts[href]),
        current: i == r.section,
        done: r.completed.contains(href),
      ),
  ];
}
