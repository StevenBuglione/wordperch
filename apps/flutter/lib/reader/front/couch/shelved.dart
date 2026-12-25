import 'package:material_ui/material_ui.dart';

import '../../../data/browse.dart';
import '../../../data/catalog.dart';
import '../../../kit.dart';
import '../../../ui/couch/standing.dart';
import '../../artwork.dart';
import '../../library_session.dart';
import '../portrait.dart';
import '../seated_cover.dart';
import 'look.dart';

abstract final class ShelvedSize {
  static const wide = 222.0, tall = 320.0;
  static const columns = 7;
  static const space = 29.0, between = 43.0;
  static const title = 24.0, note = 21.0;
  static const _under = 14.0, _pushed = 26.0;

  static double extent(BuildContext context) =>
      tall +
      _under +
      CouchSize.lines(context, title, 1) +
      CouchSize.lines(context, note, 1) +
      2;
}

class Shelved extends StatelessWidget {
  const Shelved({
    required this.title,
    required this.child,
    this.note,
    super.key,
  });
  final String title;
  final String? note;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final up = Standing.of(context);
    return OverflowBox(
      alignment: AlignmentDirectional.topStart,
      maxHeight: double.infinity,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          SizedBox(
            height: ShelvedSize.tall,
            child: Align(
              alignment: AlignmentDirectional.bottomStart,
              child: child,
            ),
          ),
          AnimatedContainer(
            duration: motion(context, CouchLook.change.inMilliseconds),
            curve: Curves.easeOutCubic,
            height: up ? ShelvedSize._pushed : ShelvedSize._under,
          ),
          text(
            title,
            ShelvedSize.title,
            weight: FontWeight.w600,
            tracking: -.3,
            lines: 1,
          ),
          gap(2),
          if (note case final line?)
            text(
              line,
              ShelvedSize.note,
              tracking: -.1,
              lines: 1,
              color: Tones.of(context).ink.withValues(alpha: .66),
            ),
        ],
      ),
    );
  }
}

class EdgedLift extends StatelessWidget {
  const EdgedLift({required this.radius, required this.child, super.key});
  final double radius;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final up = Standing.of(context);
    return Lifted(
      by: 1.09,
      tilt: .5,
      radius: radius,
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          Standing(false, child: child),
          if (up) Positioned.fill(child: WhiteEdge(radius)),
        ],
      ),
    );
  }
}

class WhiteEdge extends StatelessWidget {
  const WhiteEdge(this.radius, {super.key});
  final double radius;

  static const _wide = 4.0;

  @override
  Widget build(BuildContext context) => IgnorePointer(
    child: DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(radius),
        border: Border.all(
          color: Colors.white,
          width: _wide,
          strokeAlign: BorderSide.strokeAlignOutside,
        ),
      ),
    ),
  );
}

class WholeCover extends StatelessWidget {
  const WholeCover(this.session, this.book, {super.key});
  final LibrarySession session;
  final CoverRef book;

  @override
  Widget build(BuildContext context) => EdgedLift(
    radius: 8,
    child: SeatedCover(
      session,
      book,
      ShelvedSize.tall,
      widest: ShelvedSize.wide,
    ),
  );
}

class FannedCovers extends StatelessWidget {
  const FannedCovers(this.session, this.books, {super.key});
  final LibrarySession session;
  final List<CoverRef> books;

  static const _tall = 268.0, _wide = 172.0, _turn = .115, _apart = 24.0;

  @override
  Widget build(BuildContext context) {
    final shown = books.take(3).toList();
    if (shown.length < 2) return WholeCover(session, shown.first);
    Widget behind(CoverRef book, int side) => Transform(
      alignment: Alignment.bottomCenter,
      transform: Matrix4.translationValues(side * _apart, -4, 0)
        ..rotateZ(side * _turn),
      child: SeatedCover(session, book, _tall * .93, widest: _wide * .93),
    );
    return Lifted(
      by: 1.09,
      tilt: .5,
      shades: false,
      radius: 8,
      child: SizedBox(
        width: ShelvedSize.wide,
        height: ShelvedSize.tall,
        child: Stack(
          clipBehavior: Clip.none,
          alignment: Alignment.bottomCenter,
          children: [
            if (shown.length > 2) Standing(false, child: behind(shown[2], -1)),
            Standing(false, child: behind(shown[1], 1)),
            _Front(session, shown.first),
          ],
        ),
      ),
    );
  }
}

class _Front extends StatelessWidget {
  const _Front(this.session, this.book);
  final LibrarySession session;
  final CoverRef book;

  @override
  Widget build(BuildContext context) => Stack(
    clipBehavior: Clip.none,
    children: [
      DecoratedBox(
        decoration: const BoxDecoration(
          boxShadow: [
            BoxShadow(
              color: Color(0x8c000000),
              blurRadius: 26,
              offset: Offset(0, 8),
            ),
          ],
        ),
        child: Standing(
          false,
          child: SeatedCover(
            session,
            book,
            FannedCovers._tall,
            widest: FannedCovers._wide,
          ),
        ),
      ),
      if (Standing.of(context)) const Positioned.fill(child: WhiteEdge(8)),
    ],
  );
}

class AuthorFace extends StatelessWidget {
  const AuthorFace(this.session, this.author, {super.key});
  final LibrarySession session;
  final CollectionRef author;

  @override
  Widget build(BuildContext context) => switch (author.portrait) {
    final version? => ValueListenableBuilder(
      valueListenable: Portraits.of(session).watch(author.id, version),
      builder: (context, picture, _) => picture.settled && picture.image == null
          ? _cover
          : EdgedLift(
              radius: ShelvedSize.wide / 2,
              child: RoundPortrait(switch (picture.image) {
                final image? => ResizeImage(
                  image,
                  width: (ShelvedSize.wide * 1.2).ceil(),
                  policy: ResizeImagePolicy.fit,
                ),
                null => null,
              }, ShelvedSize.wide),
            ),
    ),
    null => _cover,
  };

  Widget get _cover => switch (author.covers.firstOrNull) {
    final book? => WholeCover(session, book),
    null => NameCover(author.name),
  };
}

class NameCover extends StatelessWidget {
  const NameCover(this.name, {super.key});
  final String name;

  @override
  Widget build(BuildContext context) => EdgedLift(
    radius: 8,
    child: ClipRRect(
      borderRadius: BorderRadius.circular(8),
      child: SizedBox(
        width: ShelvedSize.tall * 2 / 3,
        height: ShelvedSize.tall,
        child: PlainCover(name, ShelvedSize.tall * 2 / 3),
      ),
    ),
  );
}
