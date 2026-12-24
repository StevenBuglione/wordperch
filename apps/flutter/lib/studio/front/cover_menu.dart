import 'package:material_ui/material_ui.dart';

import '../../reader/i18n/language.dart';
import '../../ui/glass_menu.dart';
import 'books.dart';
import 'jackets.dart';

Future<void> showCoverMenu(BuildContext context, FrontBook book) async {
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
      GlassMenuItem(() {}, words.readerAboutBook, Icons.info_outline),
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
