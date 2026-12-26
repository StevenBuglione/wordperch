import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/cover_shape.dart';
import '../../kit.dart';
import '../../ui/couch/button.dart';
import '../../ui/soft_fall.dart';
import '../front/cover_faces.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listening/heard_book.dart';
import '../listening/heard_cover.dart';
import '../listening/heard_words.dart';
import 'pause/stage.dart';
import 'side.dart';

class TvHeardPicture extends StatelessWidget {
  const TvHeardPicture(
    this.session,
    this.book,
    this.jacket, {
    required this.paused,
    this.onward,
    this.way,
    super.key,
  });
  final LibrarySession session;
  final HeardBook book;
  final CatalogBook jacket;
  final bool paused;
  final ({String name, VoidCallback run})? onward;
  final FocusNode? way;

  static const _large = Size(740, 740), _record = Size(648, 648);
  static const _smallBook = 560.0, _smallRecord = 470.0;
  static const _middle = 490.0, _middlePaused = 378.0;
  static const _apart = 80.0, _refused = 760.0;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: CoverFaces.of(session).watch(CoverRef.of(jacket)),
    builder: (context, face, _) {
      final record = CoverShape.record(face?.shape);
      final room = record ? _record : _large;
      final large = HeardCover.sizeIn(face, room);
      final small =
          large * ((record ? _smallRecord : _smallBook) / room.height);
      final cover = HeardCover(session, jacket, room);
      final names = _names(context);
      return TweenAnimationBuilder<double>(
        tween: Tween(end: paused ? 1 : 0),
        duration: motion(
          context,
          paused ? PauseStage.opens : PauseStage.closes,
        ),
        curve: Curves.easeInOutCubic,
        child: RepaintBoundary(child: names),
        builder: (context, at, names) {
          final size = Size.lerp(large, small, at)!;
          final tall = onward == null ? _smallBook : _refused;
          final middle = _middle + (_middlePaused - _middle) * at;
          return Stack(
            children: [
              Positioned(
                left: TvSide.edge,
                top: middle - size.height / 2,
                width: size.width,
                height: size.height,
                child: FittedBox(fit: BoxFit.fill, child: cover),
              ),
              Positioned(
                left: TvSide.edge + size.width + _apart,
                right: TvSide.edge,
                top: middle - tall / 2,
                height: tall,
                child: names!,
              ),
            ],
          );
        },
      );
    },
  );

  Widget _names(BuildContext context) => MediaQuery.withClampedTextScaling(
    maxScaleFactor: 1.3,
    child: Align(
      alignment: Alignment.centerLeft,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 860),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            text(
              book.title,
              68,
              weight: FontWeight.w700,
              tracking: -1.8,
              height: 1.08,
              lines: 3,
            ),
            gap(20),
            if (book.author case final author?)
              text(author, 36, weight: FontWeight.w500, lines: 1),
            if (book.renewing
                    ? context.words.readerListenRecordingUpdated
                    : switch (book.readBy) {
                        final reader? => context.words.listenReadBy(reader),
                        null => null,
                      }
                case final line?) ...[
              gap(6),
              text(line, 30, color: white.withValues(alpha: .84), lines: 1),
            ],
            if (book.refused(context.words) ?? book.error case final why?) ...[
              gap(28),
              text(why, 30, height: 1.35, lines: 4),
            ],
            if (onward case final onward?) ...[
              gap(38),
              CouchButton(
                onward.name,
                null,
                onward.run,
                first: true,
                node: way,
              ),
            ],
          ],
        ),
      ),
    ),
  );
}

class TvHeardShade extends StatelessWidget {
  const TvHeardShade({super.key});

  @override
  Widget build(BuildContext context) =>
      DecoratedBox(decoration: BoxDecoration(gradient: _fall));

  static final _fall = SoftFall.gradient(
    const Color(0xff000000),
    const [0, .26, .26],
    const [.24, .66, 1],
    begin: Alignment.centerLeft,
    end: Alignment.centerRight,
  );
}
