import 'package:material_ui/material_ui.dart';

import 'corners/capsule.dart';
import 'i18n/language.dart';
import 'page_timeline.dart';
import 'reading_session.dart';

class PagesLeft extends StatelessWidget {
  const PagesLeft(this.r, {super.key});
  final ReadingSession r;

  @override
  Widget build(BuildContext context) => switch (r.remaining.chapter) {
    final int minutes => QuietCapsule(
      context.words.readerMinutesLeftInChapter(minutes),
    ),
    null => const SizedBox.shrink(),
  };
}

class PagePlace extends StatelessWidget {
  const PagePlace(this.r, {super.key});
  final ReadingSession r;

  @override
  Widget build(BuildContext context) =>
      QuietCapsule(pageProgressLabel(context, r, preview: r.fraction));
}

class PageScrubber extends StatelessWidget {
  const PageScrubber(this.r, {super.key});
  final ReadingSession r;

  @override
  Widget build(BuildContext context) => const SizedBox.shrink();
}
