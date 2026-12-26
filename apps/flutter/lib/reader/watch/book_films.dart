import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/api/calls.g.dart';
import '../../data/api/models.g.dart' show BookFilm, ScreenKind;
import '../../data/films.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../shelves.dart';
import 'open.dart';

class ShownFilm {
  ShownFilm(BookFilm film)
    : series = film.kind == ScreenKind.series,
      watchable = film.watchable,
      card = VideoCard(
        work: film.work,
        kind: film.kind == ScreenKind.series
            ? VideoKind.series
            : VideoKind.film,
        title: film.title,
        year: film.year,
        pictures: film.pictures,
      );
  final VideoCard card;
  final bool series, watchable;

  String line(ReaderStrings words) => [
    if (series) words.watchTvSeries else words.watchFilm,
    if (card.year case final year?) '$year',
    if (!watchable) words.watchTrailer,
  ].join(' · ');

  void open(BuildContext context, LibrarySession session, BookAction book) =>
      unawaited(
        watchable
            ? openFilm(context, session, card, book)
            : playFilm(context, session, card, book, trailer: true),
      );
}

class FilmsOfBook extends StatefulWidget {
  const FilmsOfBook(this.session, this.of, {required this.builder, super.key});
  final LibrarySession session;
  final String of;
  final Widget Function(BuildContext context, List<ShownFilm> films) builder;

  @override
  State<FilmsOfBook> createState() => _FilmsOfBookState();
}

class _FilmsOfBookState extends State<FilmsOfBook> {
  List<ShownFilm> _films = const [];

  @override
  void initState() {
    super.initState();
    unawaited(_ask());
  }

  @override
  void didUpdateWidget(FilmsOfBook old) {
    super.didUpdateWidget(old);
    if (old.of == widget.of) return;
    _films = const [];
    unawaited(_ask());
  }

  Future<void> _ask() async {
    final book = widget.of, session = widget.session;
    if (session.offline) return;
    final calls = ApiCalls(session.api);
    try {
      final found = session.api.isDisplay
          ? await calls.displayBookScreen(book: book)
          : await calls.getBookScreen(book: book);
      if (!mounted || book != widget.of) return;
      setState(
        () => _films = [
          for (final one in found.films)
            if (one.watchable || one.trailer) ShownFilm(one),
        ],
      );
    } on ApiFailure catch (_) {}
  }

  @override
  Widget build(BuildContext context) => _films.isEmpty
      ? const SizedBox.shrink()
      : widget.builder(context, _films);
}
