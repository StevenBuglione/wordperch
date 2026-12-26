import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../library_session.dart';
import 'heard_book.dart';
import 'play_book.dart';

class HeardWatch extends StatelessWidget {
  const HeardWatch(this.session, this.book, this.builder, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final Widget Function(BuildContext context, HeardBook? playing) builder;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: session.heard,
    builder: (context, _, _) {
      final now = heardNow(session, book);
      if (now == null) return builder(context, null);
      return ListenableBuilder(
        listenable: now,
        builder: (context, _) => builder(context, now.playing ? now : null),
      );
    },
  );
}
