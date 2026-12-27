import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/browse.dart';
import '../../data/catalog.dart';
import '../../domain/note_markup.dart';
import '../../domain/study_entry.dart';
import '../../kit.dart';
import '../../ui/cover_lift.dart';
import '../../ui/worded_end.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../book_year.dart';
import '../components.dart';
import '../cover_press.dart';
import '../cover_slot.dart';
import '../first_met.dart';
import '../front/parts.dart' show readingGold;
import '../i18n/language.dart';
import '../library_session.dart';
import '../notes/placed.dart';

class MatchTile extends StatelessWidget {
  const MatchTile(
    this.title,
    this.detail,
    this.leading,
    this.open, {
    this.featured = false,
    this.percent = 0,
    this.book = true,
    this.seat = 64,
    this.held,
    this.spoken = false,
    super.key,
  });
  final Widget Function(Widget row, double radius)? held;
  final String title, detail;
  final Widget leading;
  final VoidCallback open;
  final bool featured, book, spoken;
  final double seat;
  final int percent;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final tv = d.couch;
    final phone = d.mobile && !d.short;
    final whole = spoken && stacksRows(context);
    final radius = featured || tv ? 18.0 : 12.0;
    final row = Container(
      padding: phone
          ? const EdgeInsets.symmetric(vertical: 10)
          : EdgeInsets.all(
              featured
                  ? 14
                  : tv
                  ? 12
                  : 4,
            ),
      decoration: BoxDecoration(
        color: featured && !phone
            ? Tones.of(context).ink.withValues(alpha: .06)
            : null,
        borderRadius: BorderRadius.circular(18),
      ),
      child: Row(
        spacing: 14,
        children: [
          if (phone)
            SizedBox(
              width: seat,
              child: Center(child: leading),
            )
          else
            leading,
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: phone
                  ? 3
                  : featured
                  ? 6
                  : 3,
              children: [
                text(
                  title,
                  phone
                      ? 19
                      : featured
                      ? 24
                      : tv
                      ? 28
                      : 17,
                  book: book && !d.mobile,
                  weight: phone
                      ? (featured ? FontWeight.w600 : FontWeight.w400)
                      : d.mobile
                      ? (featured ? FontWeight.w700 : FontWeight.w600)
                      : null,
                  tracking: d.mobile ? -.45 : 0,
                  lines: whole ? null : 2,
                  phone: PhoneText.body,
                ),
                if (detail.isNotEmpty)
                  text(
                    detail,
                    phone
                        ? 16
                        : featured
                        ? 15
                        : tv
                        ? 22
                        : 13,
                    color: muted,
                    tracking: phone ? -.25 : 0,
                    lines: whole
                        ? null
                        : phone
                        ? 3
                        : featured
                        ? 2
                        : 1,
                    phone: PhoneText.second,
                  ),
                if (featured && percent > 0)
                  LinearProgressIndicator(
                    value: percent / 100,
                    minHeight: 3,
                    color: d.couch ? null : readingGold(context),
                    backgroundColor: d.mobile
                        ? Tones.of(context).ink.withValues(alpha: .18)
                        : null,
                    borderRadius: BorderRadius.circular(4),
                  ),
              ],
            ),
          ),
          if (phone && featured)
            const WpGlyph(Icons.chevron_right, size: 18, color: muted),
        ],
      ),
    );
    return held?.call(row, radius) ?? Press(title, open, row, radius: radius);
  }
}

class BookMatch extends StatelessWidget {
  const BookMatch(
    this.session,
    this.book,
    this.open, {
    this.best = false,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final VoidCallback open;
  final bool best;
  @override
  Widget build(BuildContext context) {
    final number = book.volumeNumber;
    final d = displayOf(context);
    final phone = d.mobile && !d.short;
    final year = best ? null : firstYear(context, book);
    final detail = [
      if (phone && book.author != null)
        [book.author!, ?year].join(' · ')
      else
        ?book.author,
      if (book.series case final String series)
        number == null
            ? series
            : context.words.librarySearchSeriesBook(series, number),
      if (!phone || book.author == null) ?year,
      if (book.unavailable) context.words.libraryCopyUnavailable,
    ].join(phone ? '\n' : ' · ');
    return MatchTile(
      book.title,
      detail,
      CoverLift(
        phone
            ? linkedJacket(context, BookCover(session, book, best ? 88 : 76))
            : BookCover(session, book, best ? 96 : 60, lifted: true),
      ),
      open,
      held: (row, radius) =>
          CoverPress(session, book, book.title, open, row, radius: radius),
      featured: best,
      percent: book.share ?? 0,
    );
  }
}

class GroupMatch extends StatelessWidget {
  const GroupMatch(
    this.session,
    this.group,
    this.open, {
    this.featured = false,
    this.jackets = const [],
    super.key,
  });
  final List<CatalogBook> jackets;
  final bool featured;
  final LibrarySession session;
  final CollectionRef group;
  final VoidCallback open;
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch, w = context.words;
    final detail = [
      if (featured)
        group.type == GroupType.series ? w.librarySeries : w.librarySortAuthor,
      ?group.author,
      if (group.count case final int count)
        tv
            ? w.tvSearchBookCount(count, count)
            : w.libraryBookCount(count, count),
      if (group.series case final int n when n > 0 && !tv)
        w.librarySeriesCount(n, n),
    ].join(featured ? ' · ' : ', ');
    final fallback = WpGlyph(
      group.type == GroupType.series
          ? Icons.auto_awesome_motion_outlined
          : Icons.history_edu_outlined,
      color: muted,
    );
    final room = featured
        ? const Size(54, 80)
        : tv
        ? const Size(60, 90)
        : const Size(40, 60);
    return MatchTile(
      group.name,
      detail,
      featured && jackets.length > 1
          ? SizedBox(
              width: 64,
              height: 82,
              child: Stack(
                alignment: Alignment.center,
                children: [
                  for (var i = jackets.length - 1; i >= 0; i--)
                    Transform.translate(
                      offset: Offset(10 - i * 20 / (jackets.length - 1), 0),
                      child: BookCover(session, jackets[i], 64 - 4.0 * i),
                    ),
                ],
              ),
            )
          : SizedBox.fromSize(
              size: room,
              child: group.cover == null
                  ? featured
                        ? Center(
                            child: CircleAvatar(
                              radius: 30,
                              backgroundColor: Tones.of(context).control,
                              child: fallback,
                            ),
                          )
                        : fallback
                  : FutureBuilder(
                      future: session.cover(
                        group.cover!,
                        (64 * MediaQuery.devicePixelRatioOf(context)).ceil(),
                      ),
                      builder: (context, s) => s.data == null
                          ? fallback
                          : CoverSlot(
                              session,
                              CoverRef(id: group.cover!, title: group.name),
                              room,
                              (context, size) => ClipRRect(
                                borderRadius: BorderRadius.circular(6),
                                child: SizedBox.fromSize(
                                  size: size,
                                  child: Image(
                                    image: ResizeImage(
                                      s.data!,
                                      width:
                                          ((featured
                                                      ? 64
                                                      : tv
                                                      ? 60
                                                      : 40) *
                                                  MediaQuery.devicePixelRatioOf(
                                                    context,
                                                  ))
                                              .ceil(),
                                      policy: ResizeImagePolicy.fit,
                                    ),
                                    fit: BoxFit.cover,
                                    errorBuilder: (_, _, _) => fallback,
                                    excludeFromSemantics: true,
                                  ),
                                ),
                              ),
                            ),
                    ),
            ),
      open,
      featured: featured,
      book: !featured && !displayOf(context).mobile,
    );
  }
}

class PersonMatch extends StatelessWidget {
  const PersonMatch(this.item, this.open, {super.key});
  final Json item;
  final VoidCallback open;
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch, w = context.words;
    return MatchTile(
      item['name'] as String,
      metInSearch(
        w,
        item['bookTitle'] as String,
        item['mentions'] as int? ?? 1,
        item['firstChapter'],
      ),
      CircleAvatar(
        radius: tv ? 30 : 20,
        backgroundColor: glass,
        child: WpGlyph(
          item['kind'] == 'place' ? Icons.place_outlined : Icons.person_outline,
          size: tv ? 26 : 18,
          color: muted,
        ),
      ),
      open,
      book: false,
    );
  }
}

class NoteMatch extends StatelessWidget {
  const NoteMatch(this.note, this.open, {super.key});
  final Json note;
  final VoidCallback open;
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch, w = context.words;
    final quote = note['quote'] as String?,
        words = noteWords(note['body'] as String? ?? '');
    final body = previewed(withoutGaps(words.front)),
        answer = previewed(withoutGaps(words.back));
    final chapter = notePlace(w, note);
    final label = switch (note['kind']) {
      'highlight' => w.librarySearchYourHighlight,
      'note' => w.librarySearchYourNote,
      _ => w.librarySearchStudyNote,
    };
    final details = [label, if (chapter.isNotEmpty) chapter].join(', ');
    final title = body.isNotEmpty
        ? body
        : quote ?? note['title'] as String? ?? label;
    final child = Container(
      padding: EdgeInsets.all(tv ? 22 : 0).copyWith(left: tv ? 28 : 14),
      decoration: tv
          ? BoxDecoration(color: glass, borderRadius: BorderRadius.circular(16))
          : BoxDecoration(
              border: Border(
                left: BorderSide(
                  color: Tones.of(context).ink.withValues(alpha: .25),
                  width: 2,
                ),
              ),
            ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: tv ? 10 : 4,
        children: [
          if (tv)
            text(
              w.tvSearchYourNoteIn(note['bookTitle']),
              24,
              bold: true,
              lines: 1,
              phone: PhoneText.heading,
            ),
          if (quote != null)
            Text(
              quote,
              maxLines: tv ? 3 : 4,
              overflow: TextOverflow.ellipsis,
              style: type(
                tv ? 26 : onPhone(context, 17, 16),
                book: true,
                height: 1.45,
                color: Tones.of(context).resolve(body.isEmpty ? white : muted),
              ).copyWith(fontStyle: FontStyle.italic),
            ),
          if (body.isNotEmpty || quote == null)
            text(
              title,
              tv ? 28 : 17,
              book: quote == null && !displayOf(context).mobile,
              lines: answer.isEmpty ? 4 : 2,
            ),
          if (answer.isNotEmpty)
            text(answer, tv ? 24 : 15, color: muted, height: 1.4, lines: 2),
          text(details, tv ? 20 : 13, color: muted, lines: 1),
        ],
      ),
    );
    return note['bookId'] == null
        ? child
        : Press(
            [title, answer, details].where((v) => v.isNotEmpty).join(', '),
            open,
            child,
            radius: tv ? 16 : 8,
          );
  }
}

class AskMatch extends StatelessWidget {
  const AskMatch(this.term, this.open, {this.snug = false, super.key});
  final bool snug;
  final String term;
  final VoidCallback open;
  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch, w = context.words;
    final title = w.librarySearchAskAbout(term);
    final d = displayOf(context);
    if (d.mobile && !d.short) {
      final spark = WpGlyph(
        Icons.auto_awesome_outlined,
        size: 26,
        color: GlassSurface.selection(context),
      );
      return MatchTile(
        title,
        w.librarySearchAnswersStop,
        snug
            ? Align(
                alignment: AlignmentDirectional.centerStart,
                heightFactor: 1,
                child: SizedBox(width: 42, child: Center(child: spark)),
              )
            : spark,
        open,
        book: false,
        spoken: true,
        seat: snug ? 54 : 64,
      );
    }
    return Press(
      title,
      open,
      Container(
        padding: EdgeInsets.all(tv ? 18 : 14),
        decoration: BoxDecoration(
          color: Tones.of(context).ink.withValues(alpha: .045),
          borderRadius: BorderRadius.circular(tv ? 18 : 12),
        ),
        child: Row(
          spacing: 12,
          children: [
            WpGlyph(Icons.auto_awesome_outlined, size: tv ? 26 : 18),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text(title, tv ? 26 : 16, lines: 1, phone: PhoneText.body),
                  text(
                    w.librarySearchAnswersStop,
                    tv ? 20 : 13,
                    color: muted,
                    lines: 2,
                  ),
                ],
              ),
            ),
            WpGlyph(Icons.chevron_right, size: tv ? 22 : 16, color: muted),
          ],
        ),
      ),
      radius: tv ? 18 : 12,
    );
  }
}
