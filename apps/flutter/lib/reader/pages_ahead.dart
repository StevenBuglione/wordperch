import 'package:material_ui/material_ui.dart';

import '../data/reading_settings.dart';
import 'library_session.dart';
import 'page_format.dart';
import 'pages_ready.dart';
import 'quiet_warm_up.dart';
import 'reading_session.dart';
import 'warm_up.dart';

class PagesAhead {
  PagesAhead(this.context, this.session);

  static const _most = Duration(milliseconds: 12);

  final BuildContext context;
  final LibrarySession session;
  late final _step = WarmStep('pages of the last book', () async => next());

  void ask() {
    if (!context.mounted || session.readingSpot.value?.ready == null) return;
    QuietWarmUp.of(context)?.ask(_step);
  }

  bool next() {
    final spot = session.readingSpot.value, chapter = spot?.ready;
    if (!context.mounted ||
        spot?.way != ReadingWay.page ||
        chapter == null ||
        chapter.source.isEmpty) {
      return true;
    }
    final screen = Navigator.of(context).context;
    final r = ReadingSession.still(session.api, session.reader.id, chapter);
    try {
      final format = PageFormat(screen, r);
      final size = PagesReady.area(screen, format);
      if (size == null) return true;
      final page = format.resolve(size);
      return PagesReady.within(_most, page, chapter.offset, format);
    } finally {
      r.dispose();
    }
  }
}
