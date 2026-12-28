import 'dart:math' as math;

import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/reading_settings.dart';
import '../../domain/read_share.dart';
import '../../domain/reading_pace.dart';
import '../../kit.dart';
import '../../ui/cut_words.dart';
import '../chapter_name.dart';
import '../chapter_reading.dart';
import '../grown_from.dart';
import '../held_bar.dart';
import '../held_book.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listen_controller.dart';
import '../reading_session.dart';
import '../reading_time.dart';
import '../returning/desk.dart';
import 'capsule.dart';
import 'room.dart';

class PillOpened extends Notification {
  const PillOpened({required this.open});
  final bool open;
}

class PlacePill extends StatefulWidget {
  const PlacePill(
    this.session,
    this.book,
    this.r,
    this.way, {
    required this.contents,
    this.player,
    this.look,
    this.returning,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  final ReadingWay way;
  final ListenController? player;
  final ValueChanged<Growth?>? look;
  final VoidCallback contents;
  final ReturnDesk? returning;

  @override
  State<PlacePill> createState() => _PlacePillState();
}

class _PlacePillState extends State<PlacePill> {
  static const _line = 1.25;
  static const _most = 1.35, _side = 16.0;
  final _face = GlobalKey();
  bool _clear = false;

  ReadingSession get r => widget.r;
  bool get _listens => widget.way == ReadingWay.listen;

  late final Listenable _changes = switch (widget.way) {
    ReadingWay.page => r.numbered,
    ReadingWay.listen => widget.player ?? r,
    ReadingWay.focus => r,
  };

  @override
  void dispose() {
    r.openOver.forget(this);
    super.dispose();
  }

  ReadingPace get _pace => switch (widget.way) {
    ReadingWay.focus => ReadingPace(r.wpm),
    ReadingWay.listen => ReadingPace.aloud(widget.player?.rate ?? 1),
    ReadingWay.page => r.look.pace,
  };

  int? get _minutes => switch (widget.way) {
    ReadingWay.focus => ReadingPace.told(r.focusLeft().inSeconds / 60),
    ReadingWay.listen => widget.player!.minutesLeft,
    ReadingWay.page =>
      _pace.remaining(r.sections, r.href, r.offset, r.printed).chapter,
  };

  String? _left(ReaderStrings words) {
    if (!countsDown(r)) return null;
    final minutes = _minutes ?? 0;
    if (_listens) return words.readerListeningLeft(minutes, minutes);
    if (widget.way == ReadingWay.focus) {
      return words.readerHoldMinutesLeft(minutes, minutes);
    }
    final pages = r.numbered;
    return switch (pages.leftInChapter) {
      null => null,
      final left when !pages.chapterCounted => words.readerPillPagesAbout(
        math.max(2, left),
      ),
      0 => words.readerPillLastPage,
      1 => words.readerPillOnePage,
      final left => words.readerPillPages(left),
    };
  }

  List<List<String>> _lines(ReaderStrings words) {
    final minutes = _minutes;
    final time = _pace.remaining(r.sections, r.href, r.offset, r.printed);
    final rest = switch (time) {
      (:final chapter?, :final book?) => (minutes ?? chapter) + book - chapter,
      _ => null,
    };
    final last = rest != null && time.book == time.chapter;
    final share = switch (r.bookFraction) {
      final fraction? => readPercent(fraction),
      null => widget.book.percent,
    };
    return [
      if (chapterShort(words, r) case final chapter?) [chapter],
      [
        r.journal.placeIsEstimate && !r.changed
            ? words.libraryAboutPercentRead(share)
            : words.libraryPercentRead(share),
        if (minutes != null && !last && countsDown(r))
          _listens
              ? words.readerListeningLeft(minutes, minutes)
              : words.readerMinutesLeftInChapter(minutes, minutes),
      ],
      if (rest != null) [_bookLeft(words, rest)],
    ];
  }

  String _bookLeft(ReaderStrings words, int minutes) {
    final time = spelledTime(words, math.max(1, minutes));
    return _listens
        ? words.readerPillBookListening(leadingCount(time), time)
        : words.readerPillBook(leadingCount(time), time);
  }

  Rect? get _place => switch (_face.currentContext?.findRenderObject()) {
    final RenderBox box when !MediaQuery.disableAnimationsOf(context) =>
      box.localToGlobal(Offset.zero) & box.size,
    _ => null,
  };

  void _open(Rect? from) {
    final into = _place;
    widget.look?.call(
      from == null || into == null ? null : Growth(from: from, into: into),
    );
  }

  void _tapped() {
    if (widget.look == null) return widget.contents();
    _open(_place);
  }

  void _folds(Rect card) {
    if (_clear || card.overlaps(CornerRoom.of(context).close)) return;
    _clear = true;
    const PillOpened(open: false).dispatch(context);
  }

  void _shown(VoidCallback? close) {
    if (close != null) widget.returning?.visit.held();
    _clear = false;
    r.openOver.show(
      this,
      open: close != null,
      close: close ?? () {},
      above: true,
    );
    PillOpened(open: close != null).dispatch(context);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([_changes, widget.returning]),
    builder: (context, _) {
      if (widget.way == ReadingWay.page && r.numbered.ending) {
        return const SizedBox.shrink();
      }
      final words = context.words, left = _left(words);
      final row = _listens
          ? _one(context, left ?? widget.book.title)
          : _two(context, left);
      if (widget.look == null) {
        return _button(context, words, left, null, row, {
          words.readerContents: widget.contents,
        });
      }
      final catchUp = widget.returning?.held(context);
      return HeldBar.below(
        HeldBook.reading(
          widget.session,
          widget.book,
          widget.way,
          lines: _lines,
          changes: _changes,
          catchUp: catchUp,
        ),
        row: row,
        margin: EdgeInsets.symmetric(vertical: _spare(context)),
        shown: _shown,
        folding: _folds,
        open: _open,
        choose: (_) => widget.contents(),
        bar: (show) => _button(context, words, left, show, row, {
          words.catchUpAsk: ?catchUp?.open,
          words.readerAboutBook: _tapped,
          words.readerContents: widget.contents,
        }),
      );
    },
  );

  double _spare(BuildContext context) {
    if (!_listens) return 0;
    final text = MediaQuery.textScalerOf(context).clamp(maxScaleFactor: 1.5);
    final tall = math.max(QuietCapsule.height, text.scale(13) * 1.2 + 6);
    return math.max(0, (QuietCapsule.reach - tall) / 2);
  }

  Widget _button(
    BuildContext context,
    ReaderStrings words,
    String? left,
    VoidCallback? show,
    Widget row,
    Map<String, VoidCallback> choices,
  ) => MergeSemantics(
    child: Semantics(
      onTapHint: widget.look == null
          ? words.readerContents
          : words.readerAboutBook,
      customSemanticsActions: {
        for (final MapEntry(:key, :value) in choices.entries)
          CustomSemanticsAction(label: key): value,
      },
      child: Press(
        [widget.book.title, ?chapterLine(words, r), ?left].join(', '),
        _tapped,
        ConstrainedBox(
          constraints: const BoxConstraints(minHeight: QuietCapsule.reach),
          child: Center(
            widthFactor: 1,
            heightFactor: 1,
            child: GlassSurface(key: _face, child: row),
          ),
        ),
        held: show,
        grow: false,
        feel: true,
      ),
    ),
  );

  Widget _one(BuildContext context, String left) => QuietCapsule.words(left);

  Widget _two(BuildContext context, String? left) {
    final chapter = chapterShort(context.words, r);
    final ink = Tones.of(context).ink;
    final title = type(
      PhoneText.note.size,
      weight: FontWeight.w600,
      height: _line,
      tracking: -.1,
      color: ink,
    );
    final under = type(
      PhoneText.note.size,
      height: _line,
      color: QuietCapsule.ink(Tones.of(context)),
    ).copyWith(fontFeatures: const [FontFeature.tabularFigures()]);
    return MediaQuery.withClampedTextScaling(
      maxScaleFactor: _most,
      child: ConstrainedBox(
        constraints: const BoxConstraints(minHeight: QuietCapsule.reach),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: _side, vertical: 2),
          child: Builder(
            builder: (context) => Column(
              mainAxisSize: MainAxisSize.min,
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                _cut(context, widget.book.title, title, _room(context)),
                if (chapter != null || left != null)
                  _under(context, chapter, left, under),
              ],
            ),
          ),
        ),
      ),
    );
  }

  double _room(BuildContext context) =>
      CornerRoom.of(context).topWidth - 2 * _side;

  Widget _cut(
    BuildContext context,
    String words,
    TextStyle style,
    double room,
  ) => Text(
    CutWords.on(context, words, style, lines: 1, room: room),
    maxLines: 1,
    overflow: TextOverflow.ellipsis,
    style: style,
  );

  Widget _under(
    BuildContext context,
    String? chapter,
    String? left,
    TextStyle style,
  ) {
    Widget whole(String line) => FittedBox(
      fit: BoxFit.scaleDown,
      child: Text(line, maxLines: 1, style: style),
    );
    if (chapter == null || left == null || chapterSaid(r) != null) {
      return whole([?chapter, ?left].join(' · '));
    }
    final room = _room(context), rest = ' · $left';
    final painter = TextPainter(
      text: TextSpan(text: rest, style: style),
      textDirection: Directionality.of(context),
      textScaler: MediaQuery.textScalerOf(context),
      maxLines: 1,
    )..layout();
    final taken = math.min(painter.width, room * .72);
    painter.dispose();
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Flexible(child: _cut(context, chapter, style, room - taken - 1)),
        ConstrainedBox(
          constraints: BoxConstraints(maxWidth: room * .72),
          child: whole(rest),
        ),
      ],
    );
  }
}
