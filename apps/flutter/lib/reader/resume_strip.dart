import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../data/reading_settings.dart';
import '../data/remote.dart';
import '../kit.dart';
import '../ui/haptics.dart';
import '../ui/named_line.dart';
import '../ui/phone_transport.dart';
import '../ui/wp_glyph.dart';
import 'artwork.dart';
import 'book_standing.dart';
import 'chapter_name.dart';
import 'components.dart';
import 'device_style.dart';
import 'front/reading_length.dart';
import 'held_bar.dart';
import 'held_book.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'navigation_ask.dart';
import 'portrait_dock.dart';
import 'reading_lift.dart';
import 'reading_spot.dart';
import 'reading_still.dart';
import 'remote/offer.dart';
import 'shelf_player.dart';

class ResumeStrip extends ShelfPlayer {
  const ResumeStrip(
    this.session,
    this.spot,
    this.open,
    this.dismiss, {
    required this.choose,
    required this.play,
    required this.listen,
    this.ask,
    this.tv,
    this.collapse = 0,
    super.key,
  });

  final LibrarySession session;
  final ReadingSpot spot;
  final ValueChanged<ReadingLaunch> open;
  final VoidCallback dismiss, play, listen;
  final ValueChanged<HeldMove> choose;
  final void Function(CatalogBook?, String?)? ask;
  final TvBeside? tv;
  final double collapse;

  @override
  String get restingBook => spot.book.id;
  @override
  Widget atCollapse(double fraction) => ResumeStrip(
    session,
    spot,
    open,
    dismiss,
    choose: choose,
    play: play,
    listen: listen,
    ask: ask,
    tv: tv,
    collapse: fraction,
    key: key,
  );

  Future<void> _playPause(BuildContext context, RemoteNow on) async {
    Haptics.press();
    try {
      await RemoteControl(
        session.api,
      ).command(on.id, on.playing ? 'pause' : 'play');
    } on Object catch (e) {
      if (context.mounted) toast(context, humanError(e));
    }
  }

  static const _placeRoom = 90.0;

  @override
  Widget build(BuildContext context) {
    final on = tv?.here ?? false ? tv!.tv : null;
    final w = context.words;
    final book = spot.book;
    final aloud = tv == null && book.heard != null;
    if (on == null && !aloud) {
      ReadingStill.preparePage(context, session, spot);
    }
    final mode = aloud
        ? w.settingsListen
        : switch (spot.way) {
            ReadingWay.page => w.settingsPage,
            ReadingWay.focus => w.settingsFocus,
            ReadingWay.listen => w.settingsListen,
          };
    final chapter = aloud
        ? null
        : shortChapter(w, spot.chapterSaid, spot.chapterTitle);
    final pace = aloud
        ? placeStanding(context, book) ?? ''
        : [
            if (spot.wpm case final speed?)
              w.readerWpm(speed)
            else if (spot.percent > 0 || chapter == null)
              spot.here
                  ? w.readerChapterShare(spot.percent)
                  : w.readSoFarShort(book),
          ].join();
    final description = on != null
        ? [on.name, ?on.chapter].join(' · ')
        : [?chapter, if (pace.isNotEmpty) pace].join(' · ');
    Widget quiet(String words) => text(
      words,
      14,
      lines: 1,
      height: 1.16,
      color: GlassSurface.quiet(context, Tones.of(context).coverCaption),
      phone: PhoneText.note,
    );
    bool both(BuildContext context, double room) =>
        spot.chapterTitle != null ||
        nameWithin(
              context,
              description,
              displayOf(context).mobile ? PhoneText.note.size : 14,
              room: room,
              lines: 1,
            ) ==
            description;
    final plays = on != null && on.mode != 'pages' && on.can('back');
    final roomy = MediaQuery.textScalerOf(context).scale(1) < 1.35;
    Widget onTv(double size) => WpGlyph(
      Icons.tv,
      size: size,
      color: GlassSurface.quiet(context, Tones.of(context).coverCaption),
    );
    void launch([Rect? release]) {
      if (on != null) return tv!.open();
      if (aloud) return listen();
      final render = context.findRenderObject();
      if (render is RenderBox && render.hasSize) {
        final dock = render.localToGlobal(Offset.zero) & render.size;
        open(ReadingLaunch(dock, release ?? dock, spot));
      }
    }

    final extra = ask;
    final preview = ReadingStill(session, spot, key: ObjectKey(spot));
    Widget row({
      VoidCallback? choices,
      bool jacket = true,
    }) => MediaQuery.withClampedTextScaling(
      maxScaleFactor: 1.35,
      child: SizedBox(
        height: PortraitDock.height,
        child: Row(
          children: [
            Expanded(
              child: Press(
                on != null
                    ? '${book.title}, $description, ${w.withTvTitle}'
                    : '${w.appResumeBook(book.title)}, $mode, $description',
                launch,
                Padding(
                  padding: const EdgeInsetsDirectional.only(start: 12, end: 14),
                  child: Row(
                    spacing: 10,
                    children: [
                      if (jacket)
                        SizedBox.fromSize(
                          size: PortraitDock.seat,
                          child: Center(
                            child: BookCover(
                              session,
                              book,
                              PortraitDock.seat.height,
                              cut: CoverCut.seated,
                            ),
                          ),
                        )
                      else
                        SizedBox.fromSize(size: PortraitDock.seat),
                      Expanded(
                        child: Column(
                          mainAxisAlignment: MainAxisAlignment.center,
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Flexible(
                              child: text(
                                book.title,
                                17 - collapse,
                                weight: FontWeight.w600,
                                lines: 1,
                                height: 1.15,
                                tracking: -.32,
                              ),
                            ),
                            if (roomy)
                              Flexible(
                                child: on != null
                                    ? Row(
                                        spacing: 5,
                                        children: [
                                          onTv(13),
                                          Flexible(child: quiet(description)),
                                        ],
                                      )
                                    : chapter == null
                                    ? quiet(pace)
                                    : LayoutBuilder(
                                        builder: (context, box) =>
                                            box.maxWidth < _placeRoom &&
                                                pace.isNotEmpty
                                            ? quiet(pace)
                                            : Row(
                                                children: [
                                                  Flexible(
                                                    child: NamedLine(
                                                      chapter,
                                                      14,
                                                      lines: 1,
                                                      height: 1.16,
                                                      color: GlassSurface.quiet(
                                                        context,
                                                        Tones.of(
                                                          context,
                                                        ).coverCaption,
                                                      ),
                                                      phone: PhoneText.note,
                                                    ),
                                                  ),
                                                  if (pace.isNotEmpty &&
                                                      both(
                                                        context,
                                                        box.maxWidth,
                                                      ))
                                                    quiet(' · $pace'),
                                                ],
                                              ),
                                      ),
                              ),
                          ],
                        ),
                      ),
                      Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          if (plays && !roomy) onTv(20),
                          if (tv == null && !aloud && collapse < 1 && roomy)
                            ClipRect(
                              child: Align(
                                alignment: AlignmentDirectional.centerEnd,
                                widthFactor: 1 - collapse,
                                child: Opacity(
                                  opacity: (1 - 2 * collapse).clamp(0, 1),
                                  child: Padding(
                                    padding: const EdgeInsetsDirectional.only(
                                      end: 8,
                                    ),
                                    child: ConstrainedBox(
                                      constraints: const BoxConstraints(
                                        maxWidth: 96,
                                      ),
                                      child: text(
                                        mode,
                                        14,
                                        lines: 1,
                                        weight: FontWeight.w600,
                                        phone: PhoneText.note,
                                      ),
                                    ),
                                  ),
                                ),
                              ),
                            ),
                          if (tv == null && !aloud)
                            WpGlyph(
                              Icons.keyboard_arrow_up,
                              color: Tones.of(context).ink,
                              size: 24,
                            ),
                        ],
                      ),
                    ],
                  ),
                ),
                grow: false,
                held: choices,
              ),
            ),
            if (on != null && plays)
              PhoneTransport(
                on.playing ? w.withTvPauseOn(on.name) : w.withTvPlayOn(on.name),
                on.playing ? TransportMark.pause : TransportMark.play,
                () => unawaited(_playPause(context, on)),
                mini: true,
              )
            else if (tv case final beside?)
              Press(
                w.withTvTitle,
                beside.open,
                SizedBox.square(
                  dimension: PortraitDock.height,
                  child: Center(
                    child: WpGlyph(
                      Icons.tv,
                      size: 21,
                      color: Tones.of(context).ink,
                    ),
                  ),
                ),
                feel: true,
              )
            else if (aloud)
              PhoneTransport(
                w.settingsPlay,
                TransportMark.play,
                play,
                mini: true,
              ),
            if (extra != null && collapse < 1)
              IgnorePointer(
                ignoring: collapse > 0,
                child: ClipRect(
                  child: Align(
                    widthFactor: 1 - collapse,
                    child: NavigationAsk(extra, book: book),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
    if (aloud) {
      return HeldBar(
        HeldBook.recorded(session, book, pace),
        inset: 12,
        row: row(jacket: false),
        bar: (choices) => GlassSurface.dock(child: row(choices: choices)),
        lifted: null,
        open: (_) => play(),
        choose: choose,
      );
    }
    return HeldBar(
      HeldBook.spot(session, spot, StyleScope.pace(context)),
      inset: 12,
      row: row(jacket: false),
      bar: (choices) => on != null
          ? GlassSurface.dock(child: row(choices: choices))
          : ReadingLift(
              open: open,
              spot: spot,
              preview: preview,
              dismiss: dismiss,
              child: GlassSurface.dock(child: row(choices: choices)),
            ),
      lifted: (lift) => ReadingGlimpse(
        spot,
        preview,
        frame: lift.frame,
        corner: lift.corner,
        shown: const Interval(.2, 1).transform(lift.carried),
        glass: lift.finished,
      ),
      open: launch,
      choose: choose,
    );
  }
}
