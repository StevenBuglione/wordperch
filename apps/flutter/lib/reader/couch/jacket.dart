import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/couch/glass.dart';
import '../artwork.dart';
import '../front/couch/look.dart' show CouchPage, CouchSize;
import '../library_session.dart';
import '../notebook/page_cover.dart';
import 'rows.dart';

class CouchJacket extends StatelessWidget {
  const CouchJacket(this.session, this.id, this.title, this.width, {super.key});
  final LibrarySession session;
  final String? id;
  final String title;
  final double width;

  double get _corner => (width * .05).clamp(5, 14);

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: SizedBox(
      width: width,
      height: width * 1.5,
      child: switch (id) {
        final book? => PageCover(session, book, title, width, radius: _corner),
        null => ClipRRect(
          borderRadius: BorderRadius.circular(_corner),
          child: PlainCover(title, width),
        ),
      },
    ),
  );
}

class CouchSheet extends StatelessWidget {
  const CouchSheet(
    this.session, {
    required this.book,
    required this.title,
    required this.child,
    super.key,
  });
  final LibrarySession session;
  final String? book;
  final String title;
  final Widget child;

  @override
  Widget build(BuildContext context) => switch (book) {
    final id? => CouchPage(
      session,
      CatalogBook.fromJson({'id': id, 'title': title, 'library': ''}),
      child,
    ),
    null => Scaffold(
      backgroundColor: Tones.of(context).canvas,
      body: FlatGlass(true, child: child),
    ),
  };
}

class CouchBeside extends StatelessWidget {
  const CouchBeside(
    this.session,
    this.book,
    this.title,
    this.line, {
    required this.child,
    super.key,
  });
  final LibrarySession session;
  final String? book;
  final String title, line;
  final Widget child;

  static const _width = 400.0;

  @override
  Widget build(BuildContext context) => Row(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      const SizedBox(width: CouchSize.edge),
      SizedBox(
        width: _width,
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 84),
          child: _about(),
        ),
      ),
      const SizedBox(width: 64),
      Expanded(child: child),
      const SizedBox(width: CouchSize.edge - CouchRow.inset),
    ],
  );

  Widget _about() => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Flexible(
        child: FittedBox(
          alignment: Alignment.topLeft,
          fit: BoxFit.scaleDown,
          child: CouchJacket(session, book, title, _width),
        ),
      ),
      gap(30),
      Semantics(
        header: true,
        child: text(title, CouchText.head, bold: true, tracking: -.6, lines: 3),
      ),
      if (line.isNotEmpty) ...[
        gap(8),
        text(line, CouchText.small, color: muted, lines: 2, height: 1.4),
      ],
    ],
  );
}
