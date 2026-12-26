import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/cover_shape.dart';
import '../../domain/cover_title.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/couch/standing.dart';
import '../../ui/cover_lift.dart';
import '../artwork.dart';
import '../library_session.dart';
import '../listening/heard_mark.dart';
import 'cover_faces.dart';
import 'covers_once_still.dart';

class SeatedCover extends StatelessWidget {
  const SeatedCover(
    this.session,
    this.book,
    this.height, {
    this.widest,
    this.framed = false,
    this.seat,
    this.marked = true,
    super.key,
  });
  final LibrarySession session;
  final CoverRef book;
  final double height;
  final double? widest;
  final bool framed, marked;
  final Size? seat;

  static const _trim = .09;

  bool _fills(CoverFace? face, Size size) => switch (seat) {
    final room? =>
      face?.shape == null || (face!.shape - room.aspectRatio).abs() <= _trim,
    null => !framed || CoverShape.fills(face?.shape, size.aspectRatio),
  };

  Size _size(CoverFace? face) => seat != null
      ? seat!
      : framed
      ? book.recorded
            ? CoverShape.standing(
                face?.shape,
                Size(height * CoverShape.widest, height),
              )
            : CoverShape.whole(face?.shape, height)
      : measure(face, height, widest);

  static Size measure(CoverFace? face, double height, double? widest) {
    final shape = face?.shape ?? 2 / 3;
    final width = math.min(height * shape, widest ?? height * .84);
    return Size(width, width / shape);
  }

  @override
  Widget build(BuildContext context) => CoversOnceStill(
    ready: book.drawn || CoverFaces.of(session).knows(book),
    waiting: (context) => _Seat(
      _size(null),
      height,
      child: ColoredBox(
        color: Tones.of(context).control,
        child: const SizedBox.expand(),
      ),
    ),
    child: _shown,
  );

  Widget _shown(BuildContext context) => ValueListenableBuilder(
    valueListenable: televisionOf(context) && !framed && seat == null
        ? CoverFaces.of(session).watchShape(book)
        : CoverFaces.of(session).watch(book),
    builder: (context, face, _) {
      final size = _size(face);
      final fills = _fills(face, size);
      final plain = PlainCover(
        coverTitle(book.title),
        size.width,
        author: book.author,
      );
      return _Seat(
        size,
        height,
        ground: fills ? null : face!.tint(context, book.title),
        child: HeardMark.over(
          size.width,
          shown: marked && book.recorded,
          book.drawn
              ? plain
              : CoverImage(
                  session,
                  book.id,
                  width: size.width,
                  height: size.height,
                  reveal: true,
                  fit: fills ? BoxFit.cover : BoxFit.contain,
                  fallback: plain,
                ),
        ),
      );
    },
  );
}

class SeatedPicture extends StatelessWidget {
  const SeatedPicture(
    this.picture,
    this.shape,
    this.height, {
    this.widest,
    super.key,
  });
  final ImageProvider picture;
  final double shape, height;
  final double? widest;

  @override
  Widget build(BuildContext context) => _Seat(
    SeatedCover.measure(CoverFace(shape: shape), height, widest),
    height,
    child: Image(
      image: picture,
      fit: BoxFit.cover,
      gaplessPlayback: true,
      excludeFromSemantics: true,
    ),
  );
}

class _Seat extends StatelessWidget {
  const _Seat(this.size, this.height, {required this.child, this.ground});
  final Color? ground;
  final Size size;
  final double height;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final paper = Tones.of(context) == Tones.paper;
    final radius = BorderRadius.circular(
      (size.shortestSide * .035).clamp(2, 8),
    );
    final couch = televisionOf(context);
    return CoverLift(
      CoverStanding(
        radius: radius.topLeft.x,
        child: ExcludeSemantics(
          child: Container(
            width: size.width,
            height: size.height,
            decoration: BoxDecoration(
              color: ground,
              borderRadius: radius,
              boxShadow: couch
                  ? null
                  : [
                      BoxShadow(
                        color: Color(paper ? 0x33000000 : 0x73000000),
                        offset: Offset(0, height * .035),
                        blurRadius: height * .085,
                      ),
                      BoxShadow(
                        color: Color(paper ? 0x24000000 : 0x40000000),
                        offset: const Offset(0, 1),
                        blurRadius: 2,
                      ),
                    ],
            ),
            foregroundDecoration: BoxDecoration(
              borderRadius: radius,
              border: Border.all(
                width: .5,
                color: Color(paper ? 0x26000000 : 0x2effffff),
              ),
            ),
            child: ClipRRect(borderRadius: radius, child: child),
          ),
        ),
      ),
    );
  }
}

class CoverPile extends StatelessWidget {
  const CoverPile(
    this.session,
    this.books,
    this.height, {
    this.step = 9,
    super.key,
  });
  final LibrarySession session;
  final List<CoverRef> books;
  final double height, step;

  @override
  Widget build(BuildContext context) {
    final shown = books.take(3).toList();
    if (shown.isEmpty) return SizedBox(height: height);
    final faces = CoverFaces.of(session);
    return CoversOnceStill(
      ready: shown.first.drawn || faces.knows(shown.first),
      waiting: (_) => _pile(shown, null),
      child: (_) => ValueListenableBuilder(
        valueListenable: televisionOf(context)
            ? faces.watchShape(shown.first)
            : faces.watch(shown.first),
        builder: (_, face, _) => _pile(shown, face),
      ),
    );
  }

  Widget _pile(List<CoverRef> shown, CoverFace? face) => SizedBox(
    width:
        SeatedCover.measure(face, height, null).width +
        step * (shown.length - 1),
    height: height,
    child: Stack(
      clipBehavior: Clip.none,
      children: [
        for (final (i, book) in shown.indexed.toList().reversed)
          PositionedDirectional(
            key: ValueKey(book.id),
            start: i == 0 ? 0 : null,
            end: i == 0 ? null : step * (shown.length - 1 - i),
            bottom: 0,
            child: SeatedCover(
              session,
              book,
              height * (1 - i * .09),
              marked: false,
            ),
          ),
      ],
    ),
  );
}
