import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show Json;
import '../../data/catalog.dart';
import '../../domain/answer_source.dart';
import '../../domain/reader_citation.dart';
import '../components.dart';
import '../composer/desk.dart';
import '../leaving.dart';
import '../notebook/doors.dart';
import '../notebook/page/view.dart';
import '../reading_page.dart';

typedef OpenPlace = VoidCallback? Function(AnswerSource source);

OpenPlace doorsOf(BuildContext context, ChatDesk desk) =>
    (source) => switch (source.kind) {
      SourceKind.web => _site(context, source),
      SourceKind.chat => switch (source.thread) {
        final thread? => () => unawaited(desk.open(thread)),
        _ => null,
      },
      SourceKind.note => _note(context, desk, source),
      SourceKind.book => _page(context, desk, source),
    };

VoidCallback? _site(BuildContext context, AnswerSource source) {
  final address = outsideAddress(source.url);
  return address == null ? null : () => unawaited(leaveFor(context, address));
}

VoidCallback? _note(BuildContext context, ChatDesk desk, AnswerSource source) {
  final page = source.page;
  if (page == null) return null;
  return () {
    desk.focus.unfocus();
    final doors =
        desk.notes?.call() ??
        NotesDoors(
          session: desk.session,
          visit: (book, href, quote) =>
              unawaited(_passage(context, desk, book, href, quote)),
          ask: null,
          library: () {},
        );
    unawaited(openNotePage(context, doors, id: page, line: source.block));
  };
}

Future<void> _passage(
  BuildContext context,
  ChatDesk desk,
  CatalogBook book,
  String href,
  String? quote,
) async {
  if (!context.mounted) return;
  await openCitedPassage(
    context,
    desk.session,
    book,
    ReaderCitation(book.id, href, quote ?? ''),
  );
}

String? answeredBook(ChatDesk desk) =>
    desk.chat.thread?['book'] as String? ?? desk.within?.id;

VoidCallback? _page(BuildContext context, ChatDesk desk, AnswerSource source) {
  if (source.whole) return _whole(desk, source);
  final book = source.book ?? answeredBook(desk);
  if (book == null || !source.placed || desk.session.offline) return null;
  return () => unawaited(_visit(context, desk, book, source));
}

VoidCallback? _whole(ChatDesk desk, AnswerSource source) {
  final show = desk.session.showBook;
  if (show == null) return null;
  return () {
    desk.focus.unfocus();
    show(
      CatalogBook.fromJson({
        'id': source.book,
        'title': source.label,
        'library': '',
      }),
    );
  };
}

final _leaving = Expando<bool>();

Future<void> _visit(
  BuildContext context,
  ChatDesk desk,
  String id,
  AnswerSource source,
) async {
  if (_leaving[desk] ?? false) return;
  _leaving[desk] = true;
  try {
    desk.focus.unfocus();
    final here = desk.within;
    final book = here != null && here.id == id
        ? here
        : CatalogBook.fromJson(
            (await desk.session.catalog.details(id))['book'] as Json,
          );
    if (!context.mounted) return;
    await openCitedPassage(
      context,
      desk.session,
      book,
      ReaderCitation(
        book.id,
        '${source.href}#${source.start}',
        source.onPage!,
        end: source.end,
      ),
    );
  } on Object catch (e) {
    if (context.mounted) toast(context, humanError(e));
  } finally {
    _leaving[desk] = false;
  }
}
