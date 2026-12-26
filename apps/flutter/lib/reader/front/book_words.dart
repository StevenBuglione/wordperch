import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'about_sheet.dart';
import 'parts.dart';

class BookBlurbs {
  BookBlurbs._(this._session) {
    _session.addListener(_known.clear);
  }
  final LibrarySession _session;
  final _known = <String, String?>{};
  Future<void> _last = Future.value();

  static final _all = Expando<BookBlurbs>();
  static BookBlurbs of(LibrarySession session) =>
      _all[session] ??= BookBlurbs._(session);

  String? said(String id) => _known[id];

  Future<String?> find(String id, bool Function() wanted) {
    final asked = _last.then((_) async {
      if (_known.containsKey(id)) return _known[id];
      if (!wanted()) return null;
      try {
        final about = (await _session.catalog.details(id))['about'];
        final words = switch (about) {
          {'summary': final String told} => told.trim(),
          _ => '',
        };
        return _known[id] = words.isEmpty ? null : words;
      } on Object catch (_) {
        return null;
      }
    });
    _last = asked;
    return asked;
  }
}

class BookWords extends StatefulWidget {
  const BookWords(
    this.session,
    this.book, {
    this.earlier,
    this.size = PhoneText.second,
    this.lines,
    this.heading,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final String? earlier, heading;
  final PhoneText size;
  final int? lines;

  @override
  State<BookWords> createState() => _BookWordsState();
}

class _BookWordsState extends State<BookWords> {
  late String? _said = BookBlurbs.of(widget.session).said(widget.book.id);

  @override
  void initState() {
    super.initState();
    unawaited(_find());
  }

  @override
  void didUpdateWidget(BookWords old) {
    super.didUpdateWidget(old);
    if (old.book.id == widget.book.id) return;
    _said = BookBlurbs.of(widget.session).said(widget.book.id);
    unawaited(_find());
  }

  Future<void> _find() async {
    final id = widget.book.id;
    bool wanted() => mounted && widget.book.id == id;
    final found = await BookBlurbs.of(widget.session).find(id, wanted);
    if (wanted() && found != _said) setState(() => _said = found);
  }

  @override
  Widget build(BuildContext context) {
    final said = _said, words = context.words, book = widget.book;
    if (said == null) return const SizedBox.shrink();
    void open() => unawaited(
      showBlurb(
        context,
        book.title,
        said,
        session: widget.session,
        book: book,
        earlier: widget.earlier,
      ),
    );
    if (widget.earlier == null) {
      return AboutText(
        said,
        size: widget.size,
        lines: widget.lines,
        heading: widget.heading,
        name: words.readerAboutTitle(book.title),
        open: open,
      );
    }
    return Press(
      '${words.libraryShowDescription}, ${book.title}',
      open,
      Container(
        constraints: const BoxConstraints(minHeight: 44),
        alignment: AlignmentDirectional.centerStart,
        child: text(
          words.libraryShowDescription,
          widget.size.size,
          color: quiet(context),
          tracking: -.2,
        ),
      ),
      radius: UiCorner.small,
      grow: false,
    );
  }
}
