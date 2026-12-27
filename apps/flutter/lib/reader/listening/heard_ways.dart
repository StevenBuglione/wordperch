import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/reading_settings.dart';
import '../../data/recorded_copy.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../front/parts.dart';
import '../front/reading_button.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../shelves.dart';
import 'heard_watch.dart';
import 'play_book.dart';
import 'recorded_line.dart';

class HeardWays extends StatelessWidget {
  const HeardWays(
    this.session,
    this.book,
    this.copy, {
    required this.read,
    required this.room,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final RecordedCopy copy;
  final BookAction read;
  final double room;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final ink = Tones.of(context).ink;
    if (!copy.playable) {
      return text(
        unheardIn(words, copy.unheard),
        PhoneText.second.size,
        color: ink,
        lines: 8,
      );
    }
    final both = !copy.alone && !giantText(context);
    final listen = HeardWatch(
      session,
      book,
      (context, playing) => FrontButton(
        playing != null
            ? words.readerPlaybackPause
            : copy.percent == null
            ? words.libraryListen
            : words.libraryBookResume,
        playing?.pause ?? () => unawaited(playBook(context, session, book)),
        icon: playing != null ? Icons.pause_rounded : Icons.play_arrow_rounded,
        width: double.infinity,
        room: both ? room - 60 : room,
        height: 50,
      ),
    );
    if (!both) return listen;
    return Row(
      spacing: 10,
      children: [
        Expanded(child: listen),
        Press(
          words.settingsPage,
          () => unawaited(
            readIn(session, book, ReadingWay.page, () => read(book)),
          ),
          Container(
            width: 50,
            height: 50,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              color: ink.withValues(alpha: .16),
            ),
            child: WpGlyph(Icons.menu_book, color: ink),
          ),
          radius: 25,
          grow: false,
        ),
      ],
    );
  }
}
