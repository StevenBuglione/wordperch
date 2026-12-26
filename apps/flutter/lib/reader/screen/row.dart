import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/book_films.dart';
import '../../data/catalog.dart';
import '../../data/location.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../collection_chrome.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../music/rows.dart' show Forward, MusicLine;
import 'page.dart';
import 'words.dart';

class BookFilmRow extends StatefulWidget {
  const BookFilmRow(this.session, this.book, {super.key});
  final LibrarySession session;
  final CatalogBook book;

  @override
  State<BookFilmRow> createState() => _BookFilmRowState();
}

class _BookFilmRowState extends State<BookFilmRow> {
  late final films = BookFilms(widget.session.api, widget.book.id);
  List<BookFilm>? shown;
  bool admin = false;

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  Future<void> _load() async {
    try {
      final (found, yes) = await (films.shown(), widget.session.admin).wait;
      if (!mounted) return;
      setState(() {
        shown = found;
        admin = yes;
      });
    } on Object catch (_) {
      return;
    }
  }

  Future<void> _open() async {
    await showPage<void>(
      context,
      CollectionDock.browse(
        context,
        BookFilmPage(widget.session, CoverRef.of(widget.book), films),
      ),
      location: ReaderLocation([
        'library',
        'film',
        widget.book.id,
      ], context.words.screenTitle),
    );
    if (mounted) await _load();
  }

  @override
  Widget build(BuildContext context) {
    final found = shown, w = context.words;
    if (found == null || found.isEmpty && !admin) {
      return const SizedBox.shrink();
    }
    final names = [
      for (final film in found) filmName(film.title, film.year),
    ].join(', ');
    final trailer = found.any((film) => film.trailer);
    final line = MusicLine(
      w.screenTitle,
      detail: found.isEmpty
          ? w.screenLinkOne
          : [names, if (trailer) w.screenHasTrailer].join(' · '),
      leading: const FilmTile(52),
      trailing: admin ? const Forward() : null,
      onTap: admin ? () => unawaited(_open()) : () {},
      divider: false,
    );
    return admin ? line : IgnorePointer(child: line);
  }
}

class FilmTile extends StatelessWidget {
  const FilmTile(this.side, {super.key});
  final double side;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return Container(
      width: side,
      height: side,
      alignment: Alignment.center,
      decoration: pane(
        radius: (side * .09).clamp(6.0, 14.0),
        fill: tones.ink.withValues(alpha: .08),
      ),
      child: WpGlyph(
        Icons.movie_outlined,
        size: side * .46,
        color: tones.secondary,
      ),
    );
  }
}
