import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/reading_settings.dart';
import '../../data/recorded_copy.dart';
import '../../domain/cover_shape.dart';
import '../../kit.dart';
import '../../ui/named_line.dart';
import '../../ui/text_ruler.dart';
import '../../ui/whole_words.dart';
import '../../ui/wp_glyph.dart';
import '../book_standing.dart';
import '../chapter_name.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listening/heard_ways.dart';
import '../reading_spot.dart';
import '../reading_time.dart';
import '../shelves.dart';
import 'author_page.dart';
import 'cover_faces.dart';
import 'held_by_tv.dart';
import 'parts.dart';
import 'reading_button.dart';
import 'reading_length.dart';
import 'resume_watch.dart';

String? _toGo(BuildContext context, int? minutes) => switch (minutes) {
  null => null,
  < 60 => context.words.libraryMinutesToGo(minutes, '$minutes'),
  _ => switch (spellMinutes(context, minutes)!) {
    final time => context.words.libraryTimeToGo(leadingCount(time), time),
  },
};

class HomeOpening extends StatelessWidget {
  const HomeOpening(
    this.session,
    this.book, {
    required this.details,
    this.read,
    this.listen,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction details;
  final BookAction? read, listen;

  static double coverHeight(BuildContext context) =>
      (MediaQuery.sizeOf(context).height * (giantText(context) ? .27 : .355))
          .clamp(210.0, 330.0);

  static List<String> standing(
    BuildContext context,
    CatalogBook book,
    ReadingSpot? saved,
  ) {
    final words = context.words;
    if (book.recording case RecordedCopy(latest: true)) {
      return [?placeStanding(context, book)];
    }
    final chapter = saved == null ? book.chapterSaid : saved.chapterSaid;
    final percent = saved?.percent ?? book.percent;
    if (percent <= 0 && saved == null) {
      return [?book.author, ?readingLength(context, book)];
    }
    if (book.startedIn != null && saved?.share == null) {
      return [words.readSoFar(book)];
    }
    final moved =
        saved != null &&
        (saved.chapter != book.chapter || saved.percent != book.percent);
    final guessed = book.estimate && !(saved?.here ?? false);
    final left = switch (saved?.ready) {
      _ when guessed => null,
      final ready? =>
        ready.look.pace
            .remaining(ready.sections, ready.href, ready.offset, ready.printed)
            .chapter,
      null when moved || (book.chapterWordsLeft ?? 0) <= 0 => null,
      null => StyleScope.pace(context).minutes(book.chapterWordsLeft, null),
    };
    final title = saved == null ? book.chapterTitle : saved.chapterTitle;
    return [
      ?shortChapter(words, chapter, title),
      _toGo(context, left) ??
          (guessed ? words.readSoFar(book) : words.libraryPercentRead(percent)),
    ];
  }

  static String _together(BuildContext context, List<String> parts) {
    final ruler = TextRuler(context);
    final room = MediaQuery.sizeOf(context).width - 66;
    if (parts.length > 1) {
      final name = nameWithin(
        context,
        parts.first,
        PhoneText.body.size,
        room: room,
        tracking: -.35,
      );
      parts = [name, ...parts.skip(1)];
    }
    final line = parts.join('  ·  ');
    double tall(String words) =>
        ruler.height(words, PhoneText.body.size, room: room, tracking: -.35);
    final fits = tall(line) <= tall('A');
    ruler.dispose();
    return fits ? line : parts.join('\n');
  }

  static BoxConstraints _underCover(BuildContext context, double cover) {
    final room = pageRoom(context);
    final least = giantText(context) ? room : math.max(210.0, cover);
    return BoxConstraints(minWidth: least, maxWidth: math.max(least, room));
  }

  @override
  Widget build(BuildContext context) {
    final height = coverHeight(context);
    final cover = CoverRef.of(book);
    return Column(
      children: [
        gap(12),
        CoverButton(session, book, height, details),
        gap(20),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 32),
          child: Semantics(
            header: true,
            child: WholeWords(
              book.title,
              PhoneText.title.size,
              room: MediaQuery.sizeOf(context).width - 64,
              weight: FontWeight.w700,
              tracking: -.85,
              height: 1.09,
              align: TextAlign.center,
              lines: giantText(context) ? 5 : 3,
            ),
          ),
        ),
        ListenableBuilder(
          listenable: Listenable.merge([session.readingSpot, session.tvOffer]),
          builder: (context, _) {
            final spot = session.readingSpot.value;
            final tv = session.tvOffer.holding(book.id);
            final saved = spot?.book.id == book.id ? spot : null;
            final said = tv == null
                ? _together(context, standing(context, book, saved))
                : '';
            final share =
                tv?.percent ?? (saved == null ? book.share : saved.share);
            return Column(
              children: [
                if (tv != null) ...[gap(5), OnTheTv(tv)],
                if (said.isNotEmpty) ...[
                  gap(5),
                  Padding(
                    padding: const EdgeInsets.symmetric(horizontal: 32),
                    child: text(
                      said,
                      PhoneText.body.size,
                      tracking: -.35,
                      color: Tones.of(context).coverCaption,
                      align: TextAlign.center,
                    ),
                  ),
                ],
                gap(18),
                ValueListenableBuilder(
                  valueListenable: CoverFaces.of(session).watch(cover),
                  builder: (context, face, _) => ConstrainedBox(
                    constraints: _underCover(
                      context,
                      CoverShape.whole(face?.shape, height).width,
                    ),
                    child: IntrinsicWidth(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        spacing: 14,
                        children: [
                          if (share != null && share > 0) PlaceLine(share),
                          if (read case final run?)
                            ResumeWatch(
                              session,
                              book.id,
                              child: tv == null
                                  ? OpeningWays(session, book, run, listen)
                                  : TakeOver(session, tv),
                            ),
                        ],
                      ),
                    ),
                  ),
                ),
              ],
            );
          },
        ),
      ],
    );
  }
}

class OpeningWays extends StatelessWidget {
  const OpeningWays(
    this.session,
    this.book,
    this.read,
    this.listen, {
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction read;
  final BookAction? listen;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    if (book.heard case final copy?) {
      return HeardWays(
        session,
        book,
        copy,
        read: read,
        room: pageRoom(context),
      );
    }
    final aloud = listen;
    final alone = aloud == null || book.percent <= 0 || giantText(context);
    final resume = ReadingButton(
      session,
      book,
      read,
      width: double.infinity,
      room: pageRoom(context, alone ? 0 : 60),
    );
    if (alone) return resume;
    return Row(
      spacing: 10,
      children: [
        Expanded(child: resume),
        FutureBuilder<ReadingWay>(
          key: ValueKey(book.id),
          future: session.openingWay(book.id),
          builder: (context, state) {
            final way =
                session.returningWay(book.id) ?? state.data ?? ReadingWay.page;
            final listening = way == ReadingWay.listen;
            final ink = Tones.of(context).ink;
            return Press(
              listening ? words.settingsPage : words.settingsListen,
              listening
                  ? () => unawaited(
                      readIn(session, book, ReadingWay.page, () => read(book)),
                    )
                  : () => aloud(book),
              Container(
                width: 50,
                height: 50,
                alignment: Alignment.center,
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: ink.withValues(alpha: .16),
                ),
                child: WpGlyph(
                  listening ? Icons.menu_book : Icons.headphones,
                  color: ink,
                ),
              ),
              radius: 25,
              grow: false,
            );
          },
        ),
      ],
    );
  }
}
