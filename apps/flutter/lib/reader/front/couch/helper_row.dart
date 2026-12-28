import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart' show ApiFailure;
import '../../../data/helpers.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/lane.dart';
import '../../components.dart';
import '../../helpers/parts.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../shelves.dart';
import 'covers.dart';
import 'look.dart';
import 'moment_card.dart';
import 'moments.dart' show SaidByBook;
import 'poster.dart';

class CouchHelper extends StatefulWidget {
  const CouchHelper(this.session, this.helper, this.open, {super.key});
  final LibrarySession session;
  final HomeHelper helper;
  final BookAction open;

  @override
  State<CouchHelper> createState() => _CouchHelperState();
}

class _CouchHelperState extends State<CouchHelper> {
  late HelperCard _card = widget.helper.card;
  bool _busy = false;

  @override
  void didUpdateWidget(CouchHelper old) {
    super.didUpdateWidget(old);
    if (old.helper != widget.helper) _card = widget.helper.card;
  }

  Future<void> _press(HelperPress press) async {
    if (_busy) return;
    _busy = true;
    final before = _card.books.firstOrNull?.id;
    try {
      final found = await widget.session.helpers.press(widget.helper.id, press);
      if (!mounted) return;
      if (found.card.books.firstOrNull?.id == before) {
        toast(context, context.words.helpersNothingFitted);
      }
      setState(() => _card = found.card);
    } on ApiFailure catch (error) {
      if (mounted) toast(context, helperProblem(context, error));
    } finally {
      _busy = false;
    }
  }

  void _book(HelperBook book) => unawaited(
    openHelperBook(
      context,
      widget.session,
      book.id,
      read: false,
      open: widget.open,
    ),
  );

  @override
  Widget build(BuildContext context) {
    final room = switch (_card) {
      HelperCard(quote: final quote?) => _quote(quote),
      HelperCard(books: [_, ...]) => _books(context),
      _ => null,
    };
    return room == null
        ? const SizedBox.shrink()
        : Padding(
            padding: EdgeInsets.only(bottom: _card.quote == null ? 80 : 0),
            child: room,
          );
  }

  Widget _quote(HelperQuote quote) {
    final said = context.words.quoted(quote.text);
    final book = quote.book;
    final from = [?book?.title, ?book?.author];
    return MomentCard(
      widget.session,
      widget.helper.name_,
      book: book == null ? null : coverOf(book),
      says: [said, ...from].join(', '),
      open: () => book == null ? null : _book(book),
      least: 300,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 70, vertical: 50),
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          mainAxisSize: MainAxisSize.min,
          children: [
            SizedBox(
              width: double.infinity,
              child: SaidByBook(said, switch (said.length) {
                <= 130 => 50,
                <= 300 => 42,
                _ => 34,
              }, from),
            ),
          ],
        ),
      ),
    );
  }

  String? _under(BuildContext context, HelperBook book) =>
      switch (book.progressPercent) {
        final percent? =>
          helperBookTime(context, book) ??
              context.words.libraryPercentRead(percent),
        null => book.day ?? helperBookTime(context, book) ?? book.author,
      };

  Widget _books(BuildContext context) {
    final books = _card.books;
    final press = _card.press;
    final first = books.first;
    final name = widget.helper.name_;
    final cover = CouchSize.cover;
    final ahead = press == null ? 0 : 1;
    HelperBook at(int i) => books[i == 0 ? 0 : i - ahead];
    bool presses(int i) => press != null && i == 1;
    return CouchBand(
      room: 420,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          CouchHeading(
            name,
            why: press == null
                ? null
                : [first.title, ?helperBookTime(context, first)].join(' · '),
            under: press == null ? 24 : 40,
          ),
          CouchShelf(
            memory: ('helper', widget.helper.id),
            count: books.length + ahead,
            width: cover.width,
            height: cover.height,
            name: (i) => presses(i)
                ? '$name, ${press!.words}'
                : helperBookName(context, at(i)),
            open: (i) => presses(i) ? unawaited(_press(press!)) : _book(at(i)),
            cell: (context, i) => presses(i)
                ? AllCell(press!.words)
                : Poster(
                    widget.session,
                    coverOf(at(i)),
                    cover.width,
                    says: _under(context, at(i)),
                  ),
          ),
        ],
      ),
    );
  }
}
