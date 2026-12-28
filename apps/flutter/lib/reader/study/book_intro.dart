import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../artwork.dart';
import '../components.dart';
import '../library_session.dart';

class StudyBookIntro extends StatelessWidget {
  const StudyBookIntro(this.session, this.book, {this.caption, super.key});
  final LibrarySession session;
  final CatalogBook book;
  final String? caption;

  @override
  Widget build(BuildContext context) {
    final display = displayOf(context);
    final height = display.couch
        ? (display.h * .39).clamp(220.0, 430.0)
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
        ],
      ),
    );
  }
}
