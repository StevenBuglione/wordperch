import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../domain/cover_title.dart';
import '../../../kit.dart';
import '../../../ui/couch/standing.dart';
import '../../artwork.dart';
import '../../library_session.dart';
import '../cover_faces.dart';

class CoverWash extends StatelessWidget {
  const CoverWash(this.session, this.book, this.size, {super.key});
  final LibrarySession session;
  final CoverRef book;
  final Size size;

  static const _small = 14.0;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: CoverFaces.of(session).watch(book),
    builder: (context, face, _) {
      final tint = face?.tint(context, book.title) ?? Tones.of(context).control;
      final small = Size(_small, _small * size.height / size.width);
      return SizedBox.fromSize(
        size: size,
        child: ColoredBox(
          color: tint,
          child: book.drawn
              ? null
              : Opacity(
                  opacity: .8,
                  child: FittedBox(
                    fit: BoxFit.fill,
                    child: SizedBox.fromSize(
                      size: small,
                      child: CoverImage(
                        session,
                        book.id,
                        width: small.width,
                        height: small.height,
                        fit: BoxFit.fill,
                        fallback: const SizedBox.shrink(),
                      ),
                    ),
                  ),
                ),
        ),
      );
    },
  );
}

class WholeCover extends StatelessWidget {
  const WholeCover(this.session, this.book, this.room, {super.key});
  final LibrarySession session;
  final CoverRef book;
  final Size room;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: CoverFaces.of(session).watch(book),
    builder: (context, face, _) {
      final size = applyBoxFit(
        BoxFit.contain,
        Size(face?.shape ?? 2 / 3, 1),
        room,
      ).destination;
      final plain = PlainCover(
        coverTitle(book.title),
        size.width,
        author: book.author,
      );
      return SizedBox.fromSize(
        size: size,
        child: book.drawn
            ? plain
            : CoverImage(
                session,
                book.id,
                width: size.width,
                height: size.height,
                reveal: true,
                fallback: plain,
              ),
      );
    },
  );
}

class Poster extends StatelessWidget {
  const Poster(this.session, this.book, this.size, {this.line, super.key});
  final LibrarySession session;
  final CoverRef book;
  final Size size;
  final String? line;

  @override
  Widget build(BuildContext context) {
    final radius = size.width * .077;
    final up = Standing.of(context);
    return Lifted(
      radius: radius,
      by: 1.1,
      tilt: .6,
      shine: false,
      child: ClipRRect(
        borderRadius: BorderRadius.circular(radius),
        child: SizedBox.fromSize(
          size: size,
          child: Stack(
            alignment: Alignment.center,
            children: [
              CoverWash(session, book, size),
              WholeCover(session, book, size),
              if (line case final said? when said.isNotEmpty)
                Positioned(
                  left: 0,
                  right: 0,
                  bottom: 0,
                  height: size.height * .3,
                  child: AnimatedOpacity(
                    opacity: up ? 1 : 0,
                    duration: motion(context, CouchLook.change.inMilliseconds),
                    child: _Facts(said, size.width),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Facts extends StatelessWidget {
  const _Facts(this.line, this.wide);
  final String line;
  final double wide;

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: const BoxDecoration(
      gradient: LinearGradient(
        begin: Alignment.bottomCenter,
        end: Alignment.topCenter,
        colors: [Color(0xe6000000), Color(0x99000000), Color(0x00000000)],
        stops: [.12, .45, 1],
      ),
    ),
    child: Align(
      alignment: Alignment.bottomCenter,
      child: Padding(
        padding: EdgeInsets.fromLTRB(8, 0, 8, wide * .06),
        child: text(
          line,
          wide > 230 ? 22 : 19,
          weight: FontWeight.w600,
          color: Colors.white,
          lines: 1,
        ),
      ),
    ),
  );
}
