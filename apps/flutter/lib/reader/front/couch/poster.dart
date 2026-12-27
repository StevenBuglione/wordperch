import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../data/cover_size.dart';
import '../../../domain/cover_title.dart';
import '../../../kit.dart';
import '../../../ui/couch/standing.dart';
import '../../artwork.dart';
import '../../library_session.dart';
import '../../listening/heard_mark.dart';
import '../cover_faces.dart';
import '../covers_once_still.dart';
import 'linked_cover.dart';

class Poster extends StatelessWidget {
  const Poster(this.session, this.book, this.width, {this.says, super.key});
  final LibrarySession session;
  final CoverRef book;
  final double width;
  final String? says;

  static const shape = 2 / 3;
  static double corner(double width) => width * .077;

  @override
  Widget build(BuildContext context) => PosterFrame(
    width: width,
    says: says,
    child: CoversOnceStill(
      ready: book.drawn || CoverFaces.of(session).knows(book),
      waiting: (context) => const SizedBox.expand(),
      child: _picture,
    ),
  );

  Widget _picture(BuildContext context) => ValueListenableBuilder(
    valueListenable: CoverFaces.of(session).watchShape(book),
    builder: (context, face, _) {
      final plain = PlainCover(
        coverTitle(book.title),
        width,
        author: book.author,
      );
      if (face == null && !book.drawn) return const SizedBox.expand();
      return HeardMark.over(
        width,
        shown: book.recorded,
        book.drawn || face!.missing
            ? LinkedCover(session, book, corner: corner(width), child: plain)
            : WholeCover(
                session,
                book,
                Size(width, width / shape),
                face.shape,
                fallback: plain,
              ),
      );
    },
  );
}

class WholeCover extends StatelessWidget {
  const WholeCover(
    this.session,
    this.book,
    this.room,
    this.shape, {
    required this.fallback,
    super.key,
  });
  final LibrarySession session;
  final CoverRef book;
  final Size room;
  final double shape;
  final Widget fallback;

  static const _near = .03;

  @override
  Widget build(BuildContext context) {
    final fills = (shape / room.aspectRatio - 1).abs() <= _near;
    final wide = shape > room.aspectRatio;
    final size = fills
        ? room
        : wide
        ? Size(room.width, room.width / shape)
        : Size(room.height * shape, room.height);
    return Stack(
      alignment: Alignment.center,
      children: [
        if (!fills) Positioned.fill(child: SoftCover(session, book)),
        SizedBox.fromSize(
          size: size,
          child: LinkedCover(
            session,
            book,
            corner: fills ? Poster.corner(room.width) : 0,
            child: CoverImage(
              session,
              book.id,
              width: size.width,
              height: size.height,
              fit: BoxFit.fill,
              pending: const SizedBox.expand(),
              fallback: fallback,
            ),
          ),
        ),
      ],
    );
  }
}

class SoftCover extends StatelessWidget {
  const SoftCover(
    this.session,
    this.book, {
    this.light = .8,
    this.fit = BoxFit.fill,
    super.key,
  });
  final LibrarySession session;
  final CoverRef book;
  final double light;
  final BoxFit fit;

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: session.cover(book.id, CoverSize.tint),
    builder: (context, found) {
      final cover = found.data;
      if (cover == null) return const SizedBox.expand();
      return Image(
        image: ResizeImage(cover, width: 6, height: 9),
        fit: fit,
        filterQuality: FilterQuality.high,
        gaplessPlayback: true,
        excludeFromSemantics: true,
        color: Color.from(alpha: 1, red: light, green: light, blue: light),
        colorBlendMode: BlendMode.modulate,
        errorBuilder: (_, _, _) => const SizedBox.expand(),
      );
    },
  );
}

class PosterFrame extends StatelessWidget {
  const PosterFrame({
    required this.width,
    required this.child,
    this.height,
    this.says,
    this.over,
    super.key,
  });
  final double width;
  final double? height;
  final String? says;
  final Widget? over;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final tall = height ?? width / Poster.shape;
    final round = Poster.corner(width);
    final radius = BorderRadius.circular(round.clamp(12, 20));
    return SizedBox(
      width: width,
      height: tall,
      child: DecoratedBox(
        decoration: BoxDecoration(
          borderRadius: radius,
          boxShadow: const [
            BoxShadow(
              color: Color(0x47000000),
              blurRadius: 26,
              offset: Offset(0, 10),
            ),
          ],
        ),
        child: Lifted(
          radius: radius.topLeft.x,
          by: 1.1,
          tilt: .6,
          shine: false,
          solid: true,
          child: ClipRRect(
            borderRadius: radius,
            child: ColoredBox(
              color: Tones.of(context).raised,
              child: Stack(
                fit: StackFit.expand,
                children: [
                  ExcludeSemantics(child: child),
                  if (says case final line?)
                    _Said(line, width, lift: over == null ? 0 : 10),
                  if (over case final line?)
                    Positioned(left: 14, right: 14, bottom: 12, child: line),
                  DecoratedBox(
                    decoration: BoxDecoration(
                      borderRadius: radius,
                      border: Border.all(color: const Color(0x14ffffff)),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _Said extends StatelessWidget {
  const _Said(this.line, this.width, {this.lift = 0});
  final String line;
  final double width, lift;

  static const _shade = [
    Color(0xf5000000),
    Color(0xf0000000),
    Color(0x99000000),
    Color(0x00000000),
  ];

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(end: Standing.of(context) ? 1 : 0),
    duration: motion(context, CouchLook.change.inMilliseconds),
    builder: (context, shown, _) => shown == 0
        ? const SizedBox.shrink()
        : Align(
            alignment: Alignment.bottomCenter,
            child: Container(
              width: double.infinity,
              padding: EdgeInsets.fromLTRB(
                12,
                width * .5,
                12,
                width * .07 + lift,
              ),
              decoration: BoxDecoration(
                gradient: LinearGradient(
                  begin: Alignment.bottomCenter,
                  end: Alignment.topCenter,
                  colors: [
                    for (final color in _shade)
                      color.withValues(alpha: color.a * shown),
                  ],
                  stops: const [0, .4, .66, 1],
                ),
              ),
              child: FittedBox(
                fit: BoxFit.scaleDown,
                child: text(
                  line,
                  width > 230 ? 22 : 20,
                  weight: FontWeight.w600,
                  tracking: -.2,
                  color: Colors.white.withValues(alpha: shown),
                  lines: 1,
                ),
              ),
            ),
          ),
  );
}
