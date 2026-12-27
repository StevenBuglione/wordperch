import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../../data/browse.dart';
import '../../../data/catalog.dart';
import '../../../domain/cover_title.dart';
import '../../../kit.dart';
import '../../../ui/couch/standing.dart';
import '../../artwork.dart';
import '../../library_session.dart';
import '../cover_faces.dart';
import '../covers_once_still.dart';
import '../portrait.dart';
import '../seated_cover.dart';
import 'look.dart';
import 'poster.dart';

class ShelvedLook {
  const ShelvedLook({
    required this.tall,
    required this.step,
    this.named = false,
    this.centered = false,
  });
  final double tall, step;
  final bool named, centered;

  static const wide = 200.0, space = 40.0, columns = 6, edge = 80.0;
  static const poster = Size(wide, 300);
  static const title = 26.0, note = 22.0, _under = 14.0, _beyond = 24.0;
  static const _drop = 12.0;

  static const books = ShelvedLook(tall: 300, step: 360);
  static const groups = ShelvedLook(tall: 252, step: 382, named: true);
  static const authors = ShelvedLook(
    tall: wide,
    step: 330,
    named: true,
    centered: true,
  );

  double extent(BuildContext context) => named
      ? tall +
            _under +
            CouchSize.lines(context, title, 1) +
            CouchSize.lines(context, note, 1)
      : tall;

  static int more(BuildContext context) =>
      MediaQuery.textScalerOf(context).scale(1) > 1 ? 2 : 1;

  double between(BuildContext context) => math.max(
    named ? _drop + CouchSize.lines(context, title, more(context)) + 8 : 36,
    step - extent(context),
  );
}

class Shelved extends StatelessWidget {
  const Shelved(
    this.look, {
    required this.title,
    required this.child,
    this.note,
    super.key,
  });
  final ShelvedLook look;
  final String title;
  final String? note;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final up = Standing.of(context);
    final more = ShelvedLook.more(context);
    return OverflowBox(
      alignment: look.centered
          ? Alignment.topCenter
          : AlignmentDirectional.topStart,
      maxWidth: ShelvedLook.wide + (look.named ? ShelvedLook._beyond : 0),
      maxHeight: double.infinity,
      child: Column(
        crossAxisAlignment: look.centered
            ? CrossAxisAlignment.center
            : CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          SizedBox(
            height: look.tall,
            child: Align(
              alignment: look.centered
                  ? Alignment.center
                  : AlignmentDirectional.bottomStart,
              child: child,
            ),
          ),
          AnimatedContainer(
            duration: motion(context, CouchLook.change.inMilliseconds),
            curve: Curves.easeOutCubic,
            height: ShelvedLook._under + (up ? ShelvedLook._drop : 0),
          ),
          Column(
            crossAxisAlignment: look.centered
                ? CrossAxisAlignment.center
                : CrossAxisAlignment.start,
            children: [
              text(
                title,
                ShelvedLook.title,
                weight: FontWeight.w600,
                tracking: -.3,
                lines: look.named && (up || more > 1) ? more + 1 : 1,
                align: look.centered ? TextAlign.center : null,
              ),
              if (note case final line? when look.named)
                text(
                  line,
                  ShelvedLook.note,
                  lines: 1,
                  color: Tones.of(context).ink.withValues(alpha: up ? .9 : .6),
                ),
            ],
          ),
        ],
      ),
    );
  }
}

class FannedCovers extends StatelessWidget {
  const FannedCovers(this.session, this.books, {super.key});
  final LibrarySession session;
  final List<CoverRef> books;

  static const _peek = 16.0, _widest = 168.0, _less = .09;

  @override
  Widget build(BuildContext context) {
    final shown = books.take(3).toList();
    final tall = ShelvedLook.groups.tall;
    return SizedBox(
      width: ShelvedLook.wide,
      height: tall,
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          for (final (i, book) in shown.indexed.toList().reversed)
            PositionedDirectional(
              key: ValueKey(book.id),
              top: 0,
              bottom: 0,
              start: i == 0 ? 0 : null,
              end: i == 0 ? null : ShelvedLook.wide - _widest - _peek * i,
              child: Align(
                alignment: AlignmentDirectional.centerStart,
                child: i == 0
                    ? SeatedCover(session, book, tall, widest: _widest)
                    : Standing(
                        false,
                        child: SeatedCover(
                          session,
                          book,
                          tall * (1 - _less * i),
                          widest: _widest,
                        ),
                      ),
              ),
            ),
        ],
      ),
    );
  }
}

class AuthorFace extends StatelessWidget {
  const AuthorFace(this.session, this.author, this.size, {super.key});
  final LibrarySession session;
  final CollectionRef author;
  final double size;

  @override
  Widget build(BuildContext context) => Lifted(
    radius: size / 2,
    by: 1.12,
    tilt: 0,
    shine: false,
    child: CoversOnceStill(
      ready: switch (author.covers.firstOrNull) {
        final book? when author.portrait == null =>
          book.drawn || CoverFaces.of(session).knows(book),
        final book => book == null && author.portrait == null,
      },
      waiting: (context) => ClipOval(
        child: SizedBox.square(
          dimension: size,
          child: ColoredBox(color: Tones.of(context).raised),
        ),
      ),
      child: _face,
    ),
  );

  Widget _face(BuildContext context) => switch (author.portrait) {
    final version? => ValueListenableBuilder(
      valueListenable: Portraits.of(
        session,
      ).watch(author.id, version, small: true),
      builder: (context, picture, _) => picture.settled && picture.image == null
          ? _known
          : RoundPortrait(switch (picture.image) {
              final image? => ResizeImage(
                image,
                width: (size * 1.25).ceil(),
                policy: ResizeImagePolicy.fit,
              ),
              null => null,
            }, size),
    ),
    null => _known,
  };

  Widget get _known => ClipOval(
    child: SizedBox.square(
      dimension: size,
      child: switch (author.covers.firstOrNull) {
        final book? => _OnItsColour(session, book, size),
        null => Center(
          child: SizedBox(
            width: size * .47,
            height: size * .7,
            child: PlainCover(author.name, size * .47),
          ),
        ),
      },
    ),
  );
}

class _OnItsColour extends StatelessWidget {
  const _OnItsColour(this.session, this.book, this.size);
  final LibrarySession session;
  final CoverRef book;
  final double size;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: CoverFaces.of(session).watchShape(book),
    builder: (context, face, _) {
      if (face == null && !book.drawn) {
        return ColoredBox(color: Tones.of(context).raised);
      }
      final shape = face?.shape ?? 2 / 3;
      final tall = shape > 1 ? size * .7 / shape : size * .7;
      final wide = tall * shape;
      final plain = PlainCover(
        coverTitle(book.title),
        wide,
        author: book.author,
      );
      return ColoredBox(
        color: Tones.of(context).raised,
        child: Stack(
          alignment: Alignment.center,
          children: [
            if (!book.drawn && face?.missing != true)
              Positioned.fill(child: SoftCover(session, book)),
            DecoratedBox(
              decoration: const BoxDecoration(
                boxShadow: [
                  BoxShadow(
                    color: Color(0x73000000),
                    blurRadius: 20,
                    offset: Offset(0, 8),
                  ),
                ],
              ),
              child: ClipRRect(
                borderRadius: BorderRadius.circular(5),
                child: SizedBox(
                  width: wide,
                  height: tall,
                  child: book.drawn
                      ? plain
                      : CoverImage(
                          session,
                          book.id,
                          width: wide,
                          height: tall,
                          pending: const SizedBox.expand(),
                          fallback: plain,
                        ),
                ),
              ),
            ),
          ],
        ),
      );
    },
  );
}

class NameCover extends StatelessWidget {
  const NameCover(this.name, this.tall, {super.key});
  final String name;
  final double tall;

  @override
  Widget build(BuildContext context) => CoverStanding(
    radius: 6,
    child: ClipRRect(
      borderRadius: BorderRadius.circular(6),
      child: SizedBox(
        width: tall * 2 / 3,
        height: tall,
        child: PlainCover(name, tall * 2 / 3),
      ),
    ),
  );
}
