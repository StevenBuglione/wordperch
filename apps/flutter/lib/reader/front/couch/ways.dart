import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../data/reading_settings.dart';
import '../../../ui/couch/button.dart';
import '../../../ui/glass_menu.dart';
import '../../desk/open.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../shelves.dart';
import '../reading_button.dart';
import 'lit.dart';

class CouchWays extends StatelessWidget {
  const CouchWays(
    this.session,
    this.book, {
    required this.read,
    required this.listen,
    required this.more,
    this.centred = false,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction? read, listen;
  final void Function(BuildContext button) more;
  final bool centred;

  void _go(ReadingWay way) =>
      unawaited(readIn(session, book, way, () => read!(book)));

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
    final run = read, aloud = listen;
    return Focus(
      canRequestFocus: false,
      skipTraversal: true,
      onFocusChange: (on) {
        if (on) BookGlow.show(context, session, CoverRef.of(book));
      },
      child: Row(
        mainAxisAlignment: centred
            ? MainAxisAlignment.center
            : MainAxisAlignment.start,
        spacing: 20,
        children: [
          if (run != null && aloud != null)
            Builder(
              builder: (button) => CouchButton(
                words.settingsListen,
                Icons.play_arrow_rounded,
                () => aloud(book),
                hold: () => unawaited(_choose(button)),
                first: true,
              ),
            ),
          if (run != null)
            Builder(
              builder: (button) => CouchButton(
                words.settingsFocus,
                null,
                () => _go(ReadingWay.focus),
                hold: () => unawaited(_choose(button)),
                first: aloud == null,
              ),
            ),
          if (run != null && hasWhereStopped(session, book))
            CouchButton(
              words.couchWhereStopped,
              Icons.history,
              () => unawaited(
                openWhereStopped(
                  context,
                  session,
                  book,
                  read: run,
                  listen: aloud,
                ),
              ),
              round: true,
            ),
          Builder(
            builder: (button) => CouchButton(
              words.libraryMore,
              Icons.more_horiz,
              () => more(button),
              first: run == null,
              round: true,
            ),
          ),
        ],
      ),
    );
  }
}
