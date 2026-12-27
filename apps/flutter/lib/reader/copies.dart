import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/api/calls.g.dart';
import '../data/api/models.g.dart' as wire;
import '../data/catalog.dart';
import '../domain/server_backups.dart' show fileSize;
import '../ui/wp_glyph.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'music/rows.dart';

class BookCopies extends StatefulWidget {
  const BookCopies(this.api, this.book, this.copies, this.read, {super.key});
  final Api api;
  final CatalogBook book;
  final List<wire.BookCopy> copies;
  final VoidCallback read;

  @override
  State<BookCopies> createState() => _BookCopies();
}

class _BookCopies extends State<BookCopies> {
  String? opening;

  Future<void> open(wire.BookCopy copy) async {
    if (opening != null) return;
    setState(() => opening = copy.id);
    try {
      await ApiCalls(widget.api).prepareBook(id: widget.book.id, copy: copy.id);
      if (mounted) widget.read();
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => opening = null);
    }
  }

  String told(BuildContext context, wire.BookCopy copy) {
    final w = context.words;
    final format = switch (copy.format) {
      null => null,
      'comic' => w.libraryCopyComic,
      final name => name.toUpperCase(),
    };
    return [
      ?format,
      if (copy.bytes case final bytes?) w.figures(fileSize(bytes)),
    ].join(' · ');
  }

  Widget row(BuildContext context, wire.BookCopy copy) {
    final w = context.words;
    final first = copy.id == widget.copies.first.id;
    return MusicLine(
      copy.library,
      detail: told(context, copy),
      leading: const WpGlyph(Icons.menu_book_outlined, size: 24),
      trailing: opening == copy.id
          ? const SizedBox.square(
              dimension: 20,
              child: CircularProgressIndicator.adaptive(),
            )
          : first
          ? Semantics(
              label: w.libraryCopyChosen,
              child: const WpGlyph(Icons.check, size: 20),
            )
          : null,
      onTap: () => unawaited(open(copy)),
      indent: 38,
      divider: copy.id != widget.copies.last.id,
      key: ValueKey(copy.id),
    );
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [for (final copy in widget.copies) row(context, copy)],
  );
}
