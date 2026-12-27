import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../data/reading_settings.dart';
import '../../../kit.dart';
import '../../../ui/couch/button.dart';
import '../../../ui/glass_menu.dart';
import '../../again.dart';
import '../../first_words.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../listening/recorded_line.dart';
import '../../previously/open.dart';
import '../../shelves.dart';
import '../reading_button.dart';
import 'here_time.dart';
import 'listen_button.dart';
import 'lit.dart';

class CouchWays extends StatelessWidget {
  const CouchWays(
    this.session,
    this.book, {
    required this.read,
    required this.listen,
    required this.more,
    this.centred = false,
    this.here,
    this.about,
    this.stopped = true,
    this.evening = const [],
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction? read, listen;
  final void Function(BuildContext button) more;
  final bool centred, stopped;
  final HereTime? here;
  final VoidCallback? about;
  final List<Widget> evening;

  void _go(ReadingWay way) {
    if (book.over && session.readAgain != null) {
      return session.readAgain!(book, way: way);
    }
    unawaited(readIn(session, book, way, () => read!(book)));
  }

  Future<void> _choose(BuildContext context) async {
    final words = context.words;
    final names = {
      if (listen != null) ReadingWay.listen: words.settingsListen,
      ReadingWay.focus: words.settingsFocus,
      ReadingWay.page: words.settingsPage,
    };
    final chosen = await showGlassMenu<ReadingWay>(
      context,
      dismiss: words.commonClose,
      origin: AlignmentDirectional.bottomStart,
      width: 360,
      items: [
        for (final MapEntry(:key, :value) in names.entries)
          GlassMenuItem(key, value, readingMarks[key]!, checked: false),
      ],
    );
    if (chosen == null) return;
    if (chosen == ReadingWay.listen) return listen!(book);
    _go(chosen);
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final again = book.over ? session.readAgain : null;
    final run = book.recorded ? null : read, aloud = listen;
    final copy = book.recording;
    final silent = book.recorded && !copy!.playable;
    final spoken = aloud != null && !silent && (read != null || copy != null);
    return FirstWords(
      session,
      aloud == null || book.recording != null ? null : book,
      child: Focus(
        canRequestFocus: false,
        skipTraversal: true,
        onFocusChange: (on) {
          if (on) BookGlow.show(context, session, CoverRef.of(book));
        },
        child: Row(
          mainAxisAlignment: centred
              ? MainAxisAlignment.center
              : MainAxisAlignment.start,
          spacing: 18,
          children: [
            if (spoken)
              ListenButton(
                session,
                book,
                here: here,
                again: again != null,
                open: again == null
                    ? () => aloud(book)
                    : () => again(book, way: ReadingWay.listen),
                hold: (button) =>
                    run == null ? more(button) : unawaited(_choose(button)),
              ),
            if (run != null)
              Builder(
                builder: (button) => CouchButton(
                  again == null ? words.settingsFocus : words.libraryReadAgain,
                  null,
                  () => _go(ReadingWay.focus),
                  hold: () => unawaited(_choose(button)),
                  first: aloud == null,
                ),
              ),
            if (stopped && run != null && canCatchUp(session, book))
              CouchButton(
                words.couchCatchUp,
                Icons.history,
                () => openCatchUp(session, book),
                round: true,
              ),
            ...evening,
            if (about case final open?)
              CouchButton(
                key: const ValueKey('about'),
                words.couchAboutBook,
                Icons.info_outline,
                open,
                round: true,
              ),
            Builder(
              key: const ValueKey('more'),
              builder: (button) => CouchButton(
                words.libraryMore,
                Icons.more_horiz,
                () => more(button),
                first: run == null && !spoken,
                round: true,
              ),
            ),
            if (silent)
              SizedBox(
                width: 760,
                child: text(unheardIn(words, copy.unheard), 24, lines: 3),
              ),
          ],
        ),
      ),
    );
  }
}
