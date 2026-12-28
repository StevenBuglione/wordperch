import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/couch/free_spot.dart';
import '../../ui/couch/glass.dart';
import '../../ui/couch/menu.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listening/heard_book.dart';
import '../listening/heard_cover.dart';
import '../listening_dock.dart';
import '../navigation.dart';

class TvPlaying extends StatelessWidget {
  const TvPlaying(this.session, this.item, {super.key});
  final LibrarySession session;
  final ListeningItem item;
  CatalogBook get book => item.book;
  HeardBook get player => item.player;

  @override
  Widget build(BuildContext context) {
    final covered = ReaderNavigation.of(context)?.covered;
    return PositionedDirectional(
      end: 48,
      top: CouchLabel.top,
      child: StandsAbove(
        child: IgnorePointer(
          child: ListenableBuilder(
            listenable: Listenable.merge([player, covered]),
            builder: (context, _) => AnimatedOpacity(
              opacity: covered?.value ?? false ? 0 : 1,
              duration: motion(context, 260),
              child: ToneScope(
                Tones.of(context) == Tones.contrast
                    ? Tones.contrast
                    : Tones.couch,
                child: Material(
                  type: MaterialType.transparency,
                  child: _sign(context, player.canPause),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _sign(BuildContext context, bool playing) {
    final words = context.words;
    return Semantics(
      container: true,
      liveRegion: true,
      label: [
        playing ? words.tvListenPlaying : words.tvListenPaused,
        book.title,
      ].join(', '),
      excludeSemantics: true,
      child: CouchGlass(
        radius: CouchLabel.height / 2,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: CouchLabel.height),
          child: Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(20, 8, 20, 8),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              spacing: 14,
              children: [
                item.heard
                    ? HeardCover(session, book, const Size(54, 54))
                    : BookCover(session, book, 54),
                Builder(
                  builder: (context) => playing
                      ? CustomPaint(
                          size: const Size(26, 24),
                          painter: _Bars(Tones.of(context).ink),
                        )
                      : WpGlyph(
                          Icons.pause,
                          size: 28,
                          color: Tones.of(context).ink,
                        ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _Bars extends CustomPainter {
  const _Bars(this.color);
  final Color color;

  static const _heights = [.45, .9, .62, 1.0];

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()..color = color;
    final step = size.width / _heights.length, width = step * .56;
    for (final (i, share) in _heights.indexed) {
      final height = size.height * share;
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          Rect.fromLTWH(
            i * step + (step - width) / 2,
            (size.height - height) / 2,
            width,
            height,
          ),
          Radius.circular(width / 2),
        ),
        paint,
      );
    }
  }

  @override
  bool shouldRepaint(_Bars old) => old.color != color;
}
