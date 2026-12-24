import 'package:material_ui/material_ui.dart';

import '../../reader/i18n/language.dart';
import '../../ui/glass_menu.dart';
import 'about_sheet.dart';
import 'books.dart';
import 'jackets.dart';
import 'lives.dart';

Future<void> showCoverMenu(
  BuildContext context,
  FrontBook book, {
  String? earlier,
}) async {
  final jackets = JacketScope.of(context);
  final words = context.words;
  final other = jackets.of(book).other;
  final run = await showGlassMenu<VoidCallback>(
    context,
    dismiss: words.commonClose,
    origin: AlignmentDirectional.topCenter,
    width: 266,
    heading: book.title,
    items: [
      if (blurbs[book.title] case final about?)
        GlassMenuItem(
          () => showBlurb(
            context,
            book.title,
            about,
            book: book,
            earlier: earlier,
          ),
          words.readerAboutBook,
          Icons.info_outline,
        ),
      GlassMenuItem(() {}, words.clientReadNext, Icons.playlist_add),
      GlassMenuItem(() {}, words.libraryMenuAdd, Icons.add_circle_outline),
      if (other != null) ...[
        null,
        GlassMenuItem(() => jackets.choose(book, other), switch (other) {
          CoverChoice.original => 'Use original cover',
          CoverChoice.designed => 'Use designed cover',
        }, Icons.image_outlined),
      ],
    ],
  );
  run?.call();
}
