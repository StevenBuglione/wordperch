import 'package:material_ui/material_ui.dart';

import '../artwork.dart';
import '../library_session.dart';
import '../notebook/page_cover.dart';

class CouchJacket extends StatelessWidget {
  const CouchJacket(this.session, this.id, this.title, this.width, {super.key});
  final LibrarySession session;
  final String? id;
  final String title;
  final double width;

  double get _corner => (width * .05).clamp(5, 14);

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: SizedBox(
      width: width,
      height: width * 1.5,
      child: switch (id) {
        final book? => PageCover(session, book, title, width, radius: _corner),
        null => ClipRRect(
          borderRadius: BorderRadius.circular(_corner),
          child: PlainCover(title, width),
        ),
      },
    ),
  );
}
