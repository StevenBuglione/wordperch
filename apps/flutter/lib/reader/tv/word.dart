import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/focus_line.dart';
import '../../domain/reading_pace.dart';
import '../../kit.dart';
import '../chapter_name.dart';
import '../device_style.dart';
import '../focus/canvas.dart';
import '../focus/palette.dart';
import '../focus/profile.dart';
import '../focus/word.dart';
import '../front/couch/lit.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../reading_session.dart';
import 'foot.dart';
import 'one_word.dart';
import 'pause/book_pause.dart';
import 'pause/host.dart';
import 'pause/source.dart';

class TvWord extends StatelessWidget {
  const TvWord(this.session, this.book, this.r, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;

  static final _sources = Expando<FocusSource>();
  FocusSource get _source => _sources[r] ??= FocusSource(r);

  @override
  Widget build(BuildContext context) {
    final host = PauseHost.of(context)!;
    return ListenableBuilder(
      listenable: Listenable.merge([r, r.turns]),
      builder: (context, _) {
        final resting = !r.playing && !r.turns.active && !host.desk.scans;
        return MobileFocusCanvas(
          session,
          book,
          r,
          playing: !resting,
          turning: r.turns.active,
          sky: BookSky(session, book, veil: resting ? .12 : .55),
          child: Builder(builder: (context) => _paused(context, host)),
        );
      },
    );
  }

  Widget _paused(BuildContext context, PauseHost host) {
    final style = PhoneFocusStyle.of(context);
    final spoken = !kIsWeb && MediaQuery.accessibleNavigationOf(context);
    final ink = style?.paint.text ?? white;
    return BookPause(
      session,
      book,
      host,
      key: ObjectKey(r),
      source: _source,
      ground:
          ink.computeLuminance() <= .5 || session.focusProfile.collection.own,
      word: style == null || spoken
          ? null
          : (
              text: r.word,
              metrics: _metrics(context, style.paint, session.focusProfile, r),
              phrase: r.playback.count > 1,
            ),
      playing: (context, {required covered}) => Stack(
        fit: StackFit.expand,
        children: [
          _Word(r, session.focusProfile, hidden: covered && !spoken),
          if (!r.turns.active) _foot(context, ink),
        ],
      ),
    );
  }

  Widget _foot(BuildContext context, Color ink) {
    final words = context.words;
    final left = _source.left(_source.here)?.inSeconds;
    final minutes = ReadingPace.told((left ?? 0) / 60);
    return TvFoot(
      share: _source.share(_source.here),
      lead: chapterLine(words, r),
      left: left == null || !countsDown(r)
          ? ''
          : words.readerHoldMinutesLeft(minutes, minutes),
      right: words.settingsWordsAMinute(r.wpm),
      ink: ink,
      strength: .62,
    );
  }
}

bool _golden(FocusPaint paint, FocusProfile profile) =>
    !profile.collection.own && paint.text.computeLuminance() > .5;

WordMetrics _metrics(
  BuildContext context,
  FocusPaint paint,
  FocusProfile profile,
  ReadingSession r,
) => TvOneWord.metrics(
  paint,
  MediaQuery.textScalerOf(context),
  serif: focusTypeface(context, r.look) == 'serif',
  golden: _golden(paint, profile),
);

class _Word extends StatefulWidget {
  const _Word(this.r, this.profile, {required this.hidden});
  final ReadingSession r;
  final FocusProfile profile;
  final bool hidden;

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
        final metrics = _metrics(context, style.paint, widget.profile, r);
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
          widget.hidden ? '' : r.word,
          style.paint,
          serif: serif,
          golden: _golden(style.paint, widget.profile),
          phrase: play.count > 1,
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
