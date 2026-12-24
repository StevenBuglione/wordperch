import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../artwork.dart';
import '../components.dart';
import '../library_session.dart';

class StudyBookIntro extends StatelessWidget {
  const StudyBookIntro(
    this.session,
    this.book, {
    this.caption,
    this.action,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final String? caption;
  final Widget? action;

  @override
  Widget build(BuildContext context) {
    final display = displayOf(context);
    final height = display.couch
        ? (display.h * .39).clamp(220.0, 430.0)
        : display.sidePanels
        ? (display.h * .26).clamp(164.0, 240.0)
        : display.portraitTablet
        ? (display.h * .218).clamp(162.0, 280.0)
        : (display.h * .162).clamp(96.0, 164.0);
    return Padding(
      padding: EdgeInsets.symmetric(vertical: display.short ? 2 : 10),
      child: Column(
        children: [
          BookCover(session, book, height, lifted: true, cut: CoverCut.whole),
          gap(display.short ? 6 : 16),
          Semantics(
            header: true,
            child: text(
              book.title,
              display.couch
                  ? 44
                  : display.short
                  ? 20
                  : onPhone(context, 22, 25),
              align: TextAlign.center,
              lines: 3,
              bold: true,
              tracking: -.8,
            ),
          ),
          if (caption != null) ...[
            gap(6),
            text(
              caption!,
              display.couch ? 26 : 16,
              align: TextAlign.center,
              color: muted,
              phone: PhoneText.second,
            ),
          ],
          if (action != null) ...[gap(display.short ? 10 : 18), action!],
        ],
      ),
    );
  }
}

class StudySpread extends StatelessWidget {
  const StudySpread(this.intro, this.details, {super.key});
  final Widget intro, details;

  @override
  Widget build(BuildContext context) {
    final tv = displayOf(context).couch;
    return Center(
      child: ConstrainedBox(
        constraints: BoxConstraints(
          maxWidth: tv ? 1480 : 924,
          minHeight: tv
              ? (displayOf(context).h * .70).clamp(350.0, 780.0)
              : (displayOf(context).h * .62).clamp(400, 640),
        ),
        child: Row(
          children: [
            Expanded(flex: tv ? 5 : 1, child: intro),
            gap(tv ? 88 : 58),
            Expanded(flex: tv ? 6 : 1, child: details),
          ],
        ),
      ),
    );
  }
}
