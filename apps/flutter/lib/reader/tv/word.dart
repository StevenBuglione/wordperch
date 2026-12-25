import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/focus_line.dart';
import '../../kit.dart';
import '../chapter_name.dart';
import '../device_style.dart';
import '../focus/canvas.dart';
import '../focus/chapter_turn.dart';
import '../focus/palette.dart';
import '../focus/profile.dart';
import '../focus/word.dart';
import '../front/couch/lit.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../reading_session.dart';
import 'foot.dart';
import 'one_word.dart';
import 'scale.dart';

class TvWord extends StatelessWidget {
  const TvWord(this.session, this.book, this.r, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;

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
      sky: BookSky(session, book, veil: .55),
      child: Builder(
        builder: (context) {
          final ink = PhoneFocusStyle.of(context)?.paint.text ?? white;
          final resting = !r.playing && !r.turns.active;
          return Stack(
            fit: StackFit.expand,
            children: [
              TvScale(
                _size,
                child: ChapterTurn(
                  r,
                  ink: ink,
                  far: true,
                  child: TvScale(
                    1 / _size,
                    child: _Word(r, session.focusProfile),
                  ),
                ),
              ),
              if (!r.turns.active)
                TvFoot(
                  share: r.fraction,
                  lead: chapterLine(context.words, r),
                  left: context.words.readerHoldMinutesLeft(
                    (r.playback.timeLeft().inSeconds / 60).round().clamp(
                      1,
                      9999,
                    ),
                  ),
                  right: context.words.settingsWordsAMinute(r.wpm),
                  ink: ink,
                  strength: resting ? 1 : .62,
                ),
            ],
          );
        },
      ),
    ),
  );
}

class _Word extends StatefulWidget {
  const _Word(this.r, this.profile);
  final ReadingSession r;
  final FocusProfile profile;

  @override
  State<_Word> createState() => _WordState();
}

class _WordState extends State<_Word> {
  Record? _layout;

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
        final golden =
            !widget.profile.collection.own &&
            style.paint.text.computeLuminance() > .5;
        final metrics = TvOneWord.metrics(
          style.paint,
          scaler,
          serif: serif,
          golden: golden,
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
          final room = box.maxWidth - 2 * WordMetrics.mobileInset - 4 - 192;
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
        return TvOneWord(
          r.word,
          style.paint,
          serif: serif,
          golden: golden,
          phrase: play.count > 1,
          resting: !r.playing && !r.turns.active,
          place: play.place,
        );
      },
    );
  }

  Widget _sentence(String value, Color ink) => Center(
    child: Padding(
      padding: const EdgeInsets.symmetric(horizontal: 180, vertical: 140),
      child: FittedBox(
        fit: BoxFit.scaleDown,
        child: SizedBox(
          width: 1500,
          child: Semantics(
            liveRegion: true,
            child: Text(
              value,
              style: type(48, book: true, height: 1.45).copyWith(color: ink),
              textAlign: TextAlign.center,
            ),
          ),
        ),
      ),
    ),
  );
}
