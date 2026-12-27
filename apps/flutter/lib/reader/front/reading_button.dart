import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/reading_settings.dart';
import '../../ui/glass_menu.dart';
import '../again.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listening/play_book.dart';
import '../shelves.dart';
import 'parts.dart';

const readingMarks = {
  ReadingWay.focus: Icons.center_focus_strong_outlined,
  ReadingWay.listen: Icons.headphones,
  ReadingWay.page: Icons.menu_book,
};

Future<void> readIn(
  LibrarySession session,
  CatalogBook book,
  ReadingWay way,
  VoidCallback read,
) async {
  final settings = await ReadingSettings.open(
    book.id,
    reader: session.reader.id,
  );
  settings.chooseWay(way);
  session.returningToShelf(book.id, way);
  read();
}

Future<ReadingWay?> chooseReadingWay(BuildContext context, ReadingWay now) {
  final words = context.words;
  final names = {
    ReadingWay.focus: words.settingsFocus,
    ReadingWay.listen: words.settingsListen,
    ReadingWay.page: words.settingsPage,
  };
  return showGlassMenu<ReadingWay>(
    context,
    dismiss: words.commonClose,
    origin: AlignmentDirectional.topCenter,
    width: 220,
    items: [
      for (final MapEntry(:key, :value) in readingMarks.entries)
        GlassMenuItem(key, names[key]!, value, checked: key == now),
    ],
  );
}

class ReadingButton extends StatelessWidget {
  const ReadingButton(
    this.session,
    this.book,
    this.open, {
    this.label,
    this.width,
    this.room,
    this.height = 50,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final BookAction open;
  final String? label;
  final double? width, room;
  final double height;

  bool get _over => book.over && label == null && session.readAgain != null;

  void _read([ReadingWay? way]) => _over
      ? session.readAgain!(book, way: way)
      : (session.readBook ?? open)(book);

  Future<void> _choose(BuildContext context, ReadingWay now) async {
    final chosen = await chooseReadingWay(context, now);
    if (chosen == null) return;
    if (_over) return _read(chosen);
    await readIn(session, book, chosen, () {
      if (context.mounted) _read();
    });
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    if (book.recorded) {
      return FrontButton(
        label ??
            (_over
                ? words.libraryListenAgain
                : book.status == 'reading'
                ? words.libraryBookResume
                : words.libraryListen),
        _over ? _read : () => unawaited(playBook(context, session, book)),
        icon: Icons.play_arrow_rounded,
        width: width,
        room: room,
        height: height,
      );
    }
    return FutureBuilder<ReadingWay>(
      key: ValueKey(book.id),
      future: session.openingWay(book.id),
      builder: (context, state) {
        final way =
            session.returningWay(book.id) ?? state.data ?? ReadingWay.page;
        return Semantics(
          hint: words.libraryChooseWay,
          child: FrontButton(
            label ??
                switch (book.status) {
                  _ when _over => words.libraryReadAgain,
                  'finished' => words.notesOpenBook,
                  'reading' => words.libraryBookResume,
                  _ => words.libraryStartReading,
                },
            () => _read(way),
            icon: readingMarks[way],
            width: width,
            room: room,
            height: height,
            hold: () => unawaited(_choose(context, way)),
          ),
        );
      },
    );
  }
}
