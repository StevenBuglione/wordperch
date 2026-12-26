import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/cover_shape.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/book_cloth.dart';
import '../../ui/couch/standing.dart';
import '../../ui/cover_tint.dart';
import '../../ui/paper_glow.dart';
import '../artwork.dart';
import '../device_style.dart';
import '../front/cover_faces.dart';
import '../library_session.dart';

class HeardCover extends StatelessWidget {
  const HeardCover(this.session, this.jacket, this.room, {super.key});
  final LibrarySession session;
  final CatalogBook jacket;
  final Size room;

  static bool isRecord(CoverFace? face) =>
      face != null && !face.missing && face.shape > CoverShape.widest;

  static Size sizeIn(CoverFace? face, Size room) => isRecord(face)
      ? CoverShape.inside(face!.shape, room)
      : CoverShape.whole(
          face?.shape,
          room.height,
          most: room.width / room.height,
        );

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: CoverFaces.of(session).watch(CoverRef.of(jacket)),
    builder: (context, face, _) => face == null
        ? SizedBox.fromSize(size: sizeIn(null, room))
        : isRecord(face)
        ? _record(context, sizeIn(face, room))
        : BookCover(
            session,
            jacket,
            room.height,
            lifted: true,
            cut: CoverCut.standing,
            most: room.width / room.height,
          ),
  );

  Widget _record(BuildContext context, Size size) {
    final corner = math.min(14.0, size.shortestSide * .045);
    return CoverStanding(
      radius: corner,
      child: ExcludeSemantics(
        child: Container(
          width: size.width,
          height: size.height,
          clipBehavior: Clip.antiAlias,
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(corner),
            boxShadow: televisionOf(context)
                ? null
                : const [
                    BoxShadow(
                      color: Colors.black45,
                      offset: Offset(0, 12),
                      blurRadius: 22,
                    ),
                  ],
          ),
          foregroundDecoration: BoxDecoration(
            borderRadius: BorderRadius.circular(corner),
            border: Border.all(color: const Color(0x1fffffff)),
          ),
          child: CoverImage(
            session,
            jacket.id,
            width: size.width,
            height: size.height,
            fallback: const SizedBox.shrink(),
            reveal: true,
          ),
        ),
      ),
    );
  }
}

class HeardCloth extends StatelessWidget {
  const HeardCloth(this.session, this.jacket, {super.key});
  final LibrarySession session;
  final CatalogBook jacket;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: CoverFaces.of(session).watch(CoverRef.of(jacket)),
    builder: (context, face, _) {
      final tones = Tones.of(context);
      if (face?.missing != true ||
          tones == Tones.contrast ||
          AccessScope.opaque(context) ||
          StyleScope.of(context)?.settings.chrome.enabled('ambient') == false) {
        return const SizedBox.shrink();
      }
      final cloth = BookCloth.of(jacket.title);
      return tones.isDark
          ? ColoredBox(
              color: Color.lerp(cloth.ground, const Color(0xff0b0b0d), .68)!,
              child: DecoratedBox(
                decoration: BoxDecoration(gradient: cloth.light),
              ),
            )
          : PaperGlow(CoverTint(cloth.ground, cloth.ground, true));
    },
  );
}

class HeardShade extends StatelessWidget {
  const HeardShade({super.key});

  @override
  Widget build(BuildContext context) => Tones.of(context).isDark
      ? const DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topCenter,
              end: Alignment.bottomCenter,
              colors: [Color(0x73000000), Color(0x66000000), Color(0x00000000)],
              stops: [0, .1, .24],
            ),
          ),
        )
      : const SizedBox.shrink();
}
