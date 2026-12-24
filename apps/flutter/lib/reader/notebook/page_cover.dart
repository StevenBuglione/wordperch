import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../artwork.dart';
import '../cover_slot.dart';
import '../library_session.dart';

class PageCover extends StatelessWidget {
  const PageCover(
    this.session,
    this.id,
    this.title,
    this.width, {
    this.radius = UiCorner.small,
    this.fallback,
    this.frame,
    super.key,
  });
  final LibrarySession session;
  final String id, title;
  final double width, radius;
  final Widget? fallback;
  final Widget Function(Widget cover)? frame;

  @override
  Widget build(BuildContext context) => CoverSlot(
    session,
    CoverRef(id: id, title: title),
    Size(width, width * 1.5),
    (context, size) {
      final cover = ClipRRect(
        borderRadius: BorderRadius.circular(radius),
        child: SizedBox.fromSize(
          size: size,
          child: CoverImage(
            session,
            id,
            width: size.width,
            height: size.height,
            fallback: fallback ?? PlainCover(title, size.width),
          ),
        ),
      );
      return frame?.call(cover) ?? cover;
    },
  );
}
