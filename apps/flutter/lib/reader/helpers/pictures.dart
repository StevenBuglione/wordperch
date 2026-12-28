import 'package:material_ui/material_ui.dart';

import '../../data/api/models.g.dart';
import '../../data/catalog.dart';
import '../../domain/sent_elsewhere.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'parts.dart';

class HelperPicture extends StatelessWidget {
  const HelperPicture(
    this.session, {
    required this.example,
    required this.books,
    this.quote,
    super.key,
  });
  final LibrarySession session;
  final String? example;
  final List<HelperBook> books;
  final String? quote;

  static const shape = Size(174, 148);

  static const _grounds = {
    'sunday-pick': (Color(0xff7b5bd6), Color(0xff35267a)),
    'morning-line': (Color(0xffe59a4f), Color(0xffa3482f)),
    'nearly-done': (Color(0xff4b6a9b), Color(0xff22334f)),
    'reading-order': (Color(0xff3f9c8a), Color(0xff1d4f52)),
    'writers-i-like': (Color(0xffc75b7a), Color(0xff6b2747)),
    'keep-finished': (Color(0xff7f9a48), Color(0xff3b4f26)),
    'reading-diary': (Color(0xffa9835c), Color(0xff553a28)),
  };
  static const _plain = (Color(0xff6c6f7c), Color(0xff33353f));

  @override
  Widget build(BuildContext context) {
    final (light, dark) = _grounds[example] ?? _plain;
    final covers = [for (final book in books) coverOf(book)];
    return ExcludeSemantics(
      child: MediaQuery.withNoTextScaling(
        child: FittedBox(
          child: Container(
            width: shape.width,
            height: shape.height,
            decoration: BoxDecoration(
              gradient: LinearGradient(
                begin: Alignment.topLeft,
                end: Alignment.bottomRight,
                colors: [light, dark],
              ),
            ),
            child: switch (example) {
              'morning-line' => _Line(quote),
              'nearly-done' when covers.isNotEmpty => _Nearly(
                session,
                covers.first,
              ),
              'reading-order' when covers.isNotEmpty => _InOrder(
                session,
                covers,
              ),
              'reading-diary' => _Diary(books.firstOrNull, quote),
              _ when covers.isNotEmpty => _Fan(session, covers),
              'nearly-done' => const _Mark(Icons.schedule),
              'reading-order' => const _Mark(Icons.library_books_outlined),
              'writers-i-like' => const _Mark(Icons.person_outline),
              'keep-finished' => const _Mark(Icons.bookmark_border),
              _ => const _Mark(Icons.lightbulb_outline),
            },
          ),
        ),
      ),
    );
  }
}

class HelperTile extends StatelessWidget {
  const HelperTile(this.picture, this.width, {this.radius, super.key});
  final HelperPicture picture;
  final double width;
  final double? radius;

  @override
  Widget build(BuildContext context) => ClipRSuperellipse(
    borderRadius: BorderRadius.circular(radius ?? UiCorner.group),
    child: SizedBox(
      width: width,
      height: width * HelperPicture.shape.height / HelperPicture.shape.width,
      child: picture,
    ),
  );
}

class SendingTile extends StatelessWidget {
  const SendingTile(this.to, this.width, {super.key});
  final Destined to;
  final double width;

  @override
  Widget build(BuildContext context) {
    final (icon, light, dark) = switch (to) {
      Destined.readwise => (
        Icons.format_quote,
        const Color(0xffe0a63f),
        const Color(0xff8a5a1c),
      ),
      Destined.folder => (
        Icons.folder_outlined,
        const Color(0xff5a8fc7),
        const Color(0xff28507f),
      ),
      Destined.address => (
        Icons.link,
        const Color(0xff6c6f7c),
        const Color(0xff33353f),
      ),
      Destined.plugin => (
        Icons.extension_outlined,
        const Color(0xff3aa5a0),
        const Color(0xff1d5558),
      ),
    };
    return ExcludeSemantics(
      child: ClipRSuperellipse(
        borderRadius: BorderRadius.circular(UiCorner.card),
        child: Container(
          width: width,
          height:
              width * HelperPicture.shape.height / HelperPicture.shape.width,
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topLeft,
              end: Alignment.bottomRight,
              colors: [light, dark],
            ),
          ),
          child: Center(child: WpGlyph(icon, size: 28, color: Colors.white)),
        ),
      ),
    );
  }
}

class _Diary extends StatelessWidget {
  const _Diary(this.book, this.quote);
  final HelperBook? book;
  final String? quote;

  static const _ink = Color(0xff3a2a1e);

  @override
  Widget build(BuildContext context) => switch (book) {
    null => const _Mark(Icons.history_edu_outlined),
    final book => Padding(
      padding: const EdgeInsets.fromLTRB(26, 20, 26, 0),
      child: Container(
        padding: const EdgeInsets.fromLTRB(14, 14, 12, 0),
        decoration: const BoxDecoration(
          color: Color(0xfffbf5e9),
          borderRadius: BorderRadius.vertical(top: Radius.circular(8)),
          boxShadow: [
            BoxShadow(
              color: Color(0x40000000),
              blurRadius: 14,
              offset: Offset(0, 4),
            ),
          ],
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 7,
          children: [
            text(
              book.title,
              PhoneText.second.size,
              weight: FontWeight.w700,
              tracking: -.3,
              height: 1.15,
              color: _ink,
              lines: 2,
            ),
            if (quote case final words?)
              Expanded(
                child: text(
                  context.words.quoted(words),
                  PhoneText.second.size,
                  book: true,
                  height: 1.25,
                  color: _ink,
                  lines: 4,
                ),
              ),
          ],
        ),
      ),
    ),
  };
}

class _Mark extends StatelessWidget {
  const _Mark(this.icon);
  final IconData icon;

  @override
  Widget build(BuildContext context) =>
      Center(child: WpGlyph(icon, size: 58, color: Colors.white));
}

class _Fan extends StatelessWidget {
  const _Fan(this.session, this.books);
  final LibrarySession session;
  final List<CoverRef> books;

  Widget _side(CoverRef book, double to) => Transform.translate(
    offset: Offset(44 * to, 8),
    child: Transform.rotate(
      angle: .16 * to,
      child: SeatedCover(session, book, 84),
    ),
  );

  @override
  Widget build(BuildContext context) => Stack(
    alignment: Alignment.center,
    children: [
      if (books.length > 1) _side(books[1], -1),
      if (books.length > 2) _side(books[2], 1),
      SeatedCover(session, books.first, 112),
    ],
  );
}

class _InOrder extends StatelessWidget {
  const _InOrder(this.session, this.books);
  final LibrarySession session;
  final List<CoverRef> books;

  static const _heights = [92.0, 68.0, 50.0];

  @override
  Widget build(BuildContext context) => Center(
    child: Row(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.end,
      spacing: 9,
      children: [
        for (final (at, book) in books.take(_heights.length).indexed)
          SeatedCover(session, book, _heights[at], widest: _heights[at] * .72),
      ],
    ),
  );
}

class _Line extends StatelessWidget {
  const _Line(this.quote);
  final String? quote;

  @override
  Widget build(BuildContext context) => switch (quote) {
    null => const _Mark(Icons.light_mode_outlined),
    final words => Padding(
      padding: const EdgeInsets.fromLTRB(18, 16, 14, 14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const WpGlyph(
            Icons.light_mode_outlined,
            size: 28,
            color: Colors.white,
          ),
          const Spacer(),
          text(
            context.words.quoted(words),
            (words.length > 26 ? PhoneText.lead : PhoneText.title).size,
            book: true,
            optical: true,
            weight: FontWeight.w500,
            height: 1.12,
            color: Colors.white,
            lines: words.length > 26 ? 4 : 3,
          ),
        ],
      ),
    ),
  };
}

class _Nearly extends StatelessWidget {
  const _Nearly(this.session, this.book);
  final LibrarySession session;
  final CoverRef book;

  @override
  Widget build(BuildContext context) => Column(
    mainAxisAlignment: MainAxisAlignment.center,
    spacing: 12,
    children: [
      SeatedCover(session, book, 94),
      Container(
        width: 118,
        height: 6,
        alignment: Alignment.centerLeft,
        decoration: BoxDecoration(
          color: Colors.white.withValues(alpha: .22),
          borderRadius: BorderRadius.circular(3),
        ),
        child: Container(
          width: 106,
          decoration: BoxDecoration(
            color: const Color(0xfff4c26b),
            borderRadius: BorderRadius.circular(3),
          ),
        ),
      ),
    ],
  );
}
