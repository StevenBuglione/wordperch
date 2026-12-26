import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

import '../data/catalog.dart';
import '../domain/cover_shape.dart';
import '../ui/adaptive.dart';
import 'front/cover_faces.dart';
import 'library_session.dart';

class CoverSlot extends StatelessWidget {
  const CoverSlot(
    this.session,
    this.book,
    this.room,
    this.builder, {
    this.alignment = Alignment.center,
    super.key,
  });
  final LibrarySession session;
  final CoverRef book;
  final Size room;
  final Alignment alignment;
  final Widget Function(BuildContext context, Size cover) builder;

  @override
  Widget build(BuildContext context) {
    if (televisionOf(context)) {
      return LayoutBuilder(
        builder: (context, bounds) => _shaped(
          CoverFaces.of(session).watchShape(book),
          bounds.constrain(room),
        ),
      );
    }
    final d = displayOf(context);
    if (!d.mobile || d.short) return builder(context, room);
    return _shaped(CoverFaces.of(session).watch(book), room);
  }

  Widget _shaped(ValueListenable<CoverFace?> shape, Size room) =>
      ValueListenableBuilder(
        valueListenable: shape,
        builder: (context, face, _) => SizedBox.fromSize(
          size: room,
          child: Align(
            alignment: alignment,
            child: builder(
              context,
              CoverShape.within(
                face == null || face.missing ? null : face.shape,
                room,
              ),
            ),
          ),
        ),
      );
}
