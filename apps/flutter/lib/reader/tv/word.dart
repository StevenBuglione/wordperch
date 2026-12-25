import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/focus_line.dart';
import '../../kit.dart';
import '../chapter_name.dart';
import '../device_style.dart';
import '../focus/canvas.dart';
import '../focus/chapter_turn.dart';
import '../focus/mobile_word.dart';
import '../focus/palette.dart';
import '../focus/word.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../reading_session.dart';
import 'pages.dart';
import 'scale.dart';

class TvWord extends StatelessWidget {
  const TvWord(
    this.session,
    this.book,
    this.r, {
    required this.covered,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  final bool covered;

  static const _size = 2.0;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([r, r.turns]),
    builder: (context, _) => MobileFocusCanvas(
      session,
      book,
      r,
      playing: r.playing || r.turns.dark,
      turning: r.turns.active,
      child: Builder(
        builder: (context) {
          final ink = PhoneFocusStyle.of(context)?.paint.text ?? white;
          final resting = !r.playing && !r.turns.active;
          return Stack(
            fit: StackFit.expand,
            children: [
              TvScale(
                _size,
                child: ChapterTurn(r, ink: ink, far: true, child: _Word(r)),
              ),
              _quiet(
                context,
                shown: resting,
                top: TvPages.head,
                [book.title, ?chapterLine(context.words, r)].join('  ·  '),
                ink,
              ),
              _quiet(
                context,
                shown: resting && !covered,
                bottom: TvPages.rowBottom + 16,
                context.words.readerHoldMinutesLeft(
                  (r.playback.timeLeft().inSeconds / 60).round().clamp(1, 9999),
                ),
                ink,
              ),
            ],
          );
        },
      ),
    ),
  );

  Widget _quiet(
    BuildContext context,
    String value,
    Color ink, {
    required bool shown,
    double? top,
    double? bottom,
  }) => Positioned(
    left: 96,
    right: 96,
    top: top,
    bottom: bottom,
    child: AnimatedOpacity(
      opacity: shown ? 1 : 0,
      duration: motion(context, shown ? 420 : 140),
      child: text(
        value,
        26,
        color: TvPages.quiet(ink),
        align: TextAlign.center,
        lines: 1,
      ),
    ),
  );
}

class _Word extends StatefulWidget {
  const _Word(this.r);
  final ReadingSession r;

  @override
  State<_Word> createState() => _WordState();
}

class _WordState extends State<_Word> {
  Record? _layout;
  static const _middle = .5;

  @override
  Widget build(BuildContext context) {
    final r = widget.r, play = r.playback;
    final style = PhoneFocusStyle.of(context);
    if (style == null) return const SizedBox.shrink();
    final spoken = !kIsWeb && MediaQuery.accessibleNavigationOf(context);
    final scaler = MediaQuery.textScalerOf(context);
    final serif = focusTypeface(context, r.look) == 'serif';
    return LayoutBuilder(
      builder: (context, box) {
        final metrics = MobileWord.metrics(
          style.paint,
          scaler,
          defaultSerif: serif,
          landscape: false,
          phrase: false,
          anchor: _middle,
        );
        final splits = !spoken && (r.look.focusVoice || r.look.words == 1);
        final now = (
          r,
          r.text,
          splits ? (box.maxWidth, metrics.fitKey) : null,
          serif,
          scaler,
          spoken,
        );
        if (_layout != now) {
          _layout = now;
          final room = box.maxWidth - 2 * WordMetrics.mobileInset - 4;
          play.layout(
            FocusLine(
              r.text,
              fits: splits ? (word) => metrics.fits(word, room) : null,
            ),
            r.offset,
            accessible: spoken,
          );
        }
        if (spoken) return _sentence(r.word, style.paint.text);
        return MobileWord(
          r.word,
          style.paint,
          defaultSerif: serif,
          phrase: play.count > 1,
          landscape: false,
          resting: !r.playing && !r.turns.active,
          place: play.place,
          side: 150,
          anchor: _middle,
        );
      },
    );
  }

  Widget _sentence(String value, Color ink) => Center(
    child: Padding(
      padding: const EdgeInsets.symmetric(horizontal: 90, vertical: 70),
      child: FittedBox(
        fit: BoxFit.scaleDown,
        child: SizedBox(
          width: 780,
          child: Semantics(
            liveRegion: true,
            child: Text(
              value,
              style: type(24, book: true, height: 1.45).copyWith(color: ink),
              textAlign: TextAlign.center,
            ),
          ),
        ),
      ),
    ),
  );
}
