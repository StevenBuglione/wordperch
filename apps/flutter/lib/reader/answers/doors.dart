import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../data/api.dart' show Json;
import '../../data/catalog.dart';
import '../../domain/answer_source.dart';
import '../../domain/reader_citation.dart';
import '../components.dart';
import '../composer/desk.dart';
import '../reading_page.dart';

typedef OpenPlace = VoidCallback? Function(AnswerSource source);

OpenPlace doorsOf(BuildContext context, ChatDesk desk) =>
    (source) => switch (source.kind) {
      SourceKind.web => _site(source),
      SourceKind.chat => switch (source.thread) {
        final thread? => () => unawaited(desk.open(thread)),
        _ => null,
      },
      SourceKind.book => _page(context, desk, source),
    };

VoidCallback? _site(AnswerSource source) {
  final url = Uri.tryParse(source.url ?? '');
  if (url == null || !url.isScheme('https') && !url.isScheme('http')) {
    return null;
  }
  return () => unawaited(launchUrl(url, mode: LaunchMode.externalApplication));
}

String? answeredBook(ChatDesk desk) =>
    desk.chat.thread?['book'] as String? ?? desk.within?.id;

VoidCallback? _page(BuildContext context, ChatDesk desk, AnswerSource source) {
  final book = answeredBook(desk);
  if (book == null || !source.placed || desk.session.offline) return null;
  return () => unawaited(_visit(context, desk, book, source));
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
