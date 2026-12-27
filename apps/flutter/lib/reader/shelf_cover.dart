import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import '../ui/cover_lift.dart';
import 'artwork.dart';
import 'components.dart';
import 'library_session.dart';

class ShelfCover extends StatelessWidget {
  const ShelfCover(
    this.session,
    this.book,
    this.height, {
    required this.linked,
    required this.progress,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final double height;
  final bool linked, progress;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final phone = d.mobile && !d.short;
    final cover = BookCover(
      session,
      book,
      height,
      alignment: Alignment.bottomCenter,
    );
    return CoverLift(
      Stack(
        children: [
          if (linked) linkedJacket(context, cover) else cover,
          if (progress)
            Positioned(
              left: phone ? 9 : 0,
              right: phone ? 9 : 0,
              bottom: phone ? 9 : 0,
              child: DecoratedBox(
                decoration: BoxDecoration(
                  borderRadius: BorderRadius.circular(4),
                  boxShadow: phone
                      ? const [BoxShadow(color: Colors.black45, blurRadius: 6)]
                      : null,
                ),
                child: LinearProgressIndicator(
                  value: (book.percent / 100).clamp(0.0, 1.0),
                  backgroundColor: Colors.black54,
                  color: Colors.white,
                  borderRadius: phone ? BorderRadius.circular(4) : null,
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class VolumeCover extends StatelessWidget {
  const VolumeCover(
    this.session,
    this.book,
    this.height,
    this.volume, {
    required this.selected,
    this.fromEdge = false,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final double height;
  final String? volume;
  final bool selected, fromEdge;

  @override
  Widget build(BuildContext context) => CoverLift(
    Stack(
      children: [
        BookCover(
          session,
          book,
          height,
          dimmed: selected,
          alignment: fromEdge ? Alignment.bottomLeft : Alignment.bottomCenter,
        ),
        if (volume case final volume?)
          Positioned(
            left: 6,
            bottom: 6,
            child: Container(
              padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 4),
              decoration: pane(fill: Colors.black87),
              child: Text(
                volume,
                style: type(
                  displayOf(context).couch ? 24 : onPhone(context, 13, 14),
                ),
              ),
            ),
          ),
      ],
    ),
  );
}
