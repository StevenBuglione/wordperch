import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/named_line.dart';
import '../ui/phone_transport.dart';
import '../ui/symbol_view.dart';
import '../ui/wp_glyph.dart';
import 'corners/gives_way.dart';
import 'i18n/language.dart';
import 'listen_options.dart';
import 'listening/heard_book.dart';
import 'listening/heard_words.dart';
import 'listening/skip_key.dart';
import 'listening/spoken_book.dart';
import 'listening_timeline.dart';
import 'live/clear.dart';
import 'page_room.dart';

class ListeningControls extends StatelessWidget {
  const ListeningControls(
    this.player, {
    required this.title,
    required this.more,
    required this.contents,
    required this.short,
    required this.gapY,
    this.bookmark,
    this.credit,
    this.note,
    this.bookLeft,
    this.lift = 1,
    super.key,
  }) : expanded = 1,
       coverRoom = 0,
       collapse = 0;

  const ListeningControls.lifting(
    this.player, {
    required this.title,
    required this.short,
    required this.gapY,
    required this.expanded,
    required this.lift,
    required this.collapse,
    required this.coverRoom,
    required bool hasBookmarks,
    this.credit,
    super.key,
  }) : more = null,
       note = null,
       bookLeft = null,
       contents = null,
       bookmark = hasBookmarks ? const SizedBox.square(dimension: 44) : null;
  final double coverRoom;
  final double expanded, collapse, lift;
  final HeardBook player;
  final String title;
  final String? credit, note, bookLeft;
  final ValueChanged<BuildContext>? more;
  final VoidCallback? contents;
  final bool short;
  final double gapY;
  final Widget? bookmark;

  @override
  Widget build(BuildContext context) {
    final w = context.words, p = player, ink = Tones.of(context).ink;
    final mini = 1 - expanded;
    final chapter = p.chapterIn(w);
    final time = mini > 0 && chapter == null ? p.bookLeft(w) : null;
    final line = p.renewing
        ? w.readerListenRecordingUpdated
        : note ?? chapter ?? time ?? '';
    final dim = ink.withValues(alpha: .77);
    final fast = motion(context, 180);
    final d = displayOf(context);
    final compact = short || MediaQuery.sizeOf(context).height < 480;
    final cornered = pageMeetsEdges(context);
    final portrait = cornered && !compact;
    Widget key(
      String label,
      IconData icon,
      VoidCallback run, {
      bool play = false,
      WpSymbol? symbol,
    }) => d.readerChrome && (d.short || d.panelLayout || !compact)
        ? PhoneTransport(
            label,
            play
                ? p.canPause
                      ? TransportMark.pause
                      : TransportMark.play
                : icon == Icons.fast_rewind_rounded
                ? TransportMark.previous
                : TransportMark.next,
            run,
            size: portrait ? (play ? 50 : 42) : null,
            symbol: symbol,
          )
        : Press(
            label,
            run,
            SizedBox.square(
              dimension: compact ? 50 : 60,
              child: Center(
                child: AnimatedSwitcher(
                  duration: fast,
                  child: symbol == null
                      ? WpGlyph(
                          icon,
                          key: ValueKey(icon),
                          size: play ? 54 : 42,
                          color: ink,
                        )
                      : SymbolView(symbol, size: 42, color: ink),
                ),
              ),
            ),
          );
    final back = skipKey(w, p.moves, ahead: false);
    final ahead = skipKey(w, p.moves, ahead: true);
    final rate = w.figures('${p.rate.toStringAsFixed(1)}×');
    Widget surface(Widget child) =>
        d.readerChrome ? GlassSurface(overArtwork: true, child: child) : child;
    final largeType = MediaQuery.textScalerOf(context).scale(1) > 1.28;
    final lines = credit != null && largeType ? 2 : 1;
    final titles = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          title,
          onPhone(context, 20, portrait ? 20 : 19) - (3 + collapse) * mini,
          weight: expanded > .5 ? FontWeight.w600 : FontWeight.w500,
          tracking: -.45 + .15 * mini,
          height: 1.26 - .11 * mini,
          lines: 1,
        ),
        if (expanded > .5 || MediaQuery.textScalerOf(context).scale(1) < 1.35)
          if (mini > 0)
            NamedLine(
              line,
              onPhone(context, 17, portrait ? 19 : 18) -
                  (onPhone(context, 3, portrait ? 5 : 4) + collapse) * mini,
              tracking: -.35 * expanded,
              height: 1.26 - .1 * mini,
              color: Color.lerp(
                time == null ? dim : dim.withValues(alpha: 0),
                ink,
                mini,
              ),
              lines: lines,
            )
          else
            text(
              line,
              onPhone(context, 17, portrait ? 19 : 18),
              tracking: -.35,
              color: dim,
              lines: lines,
            ),
        if (credit case final credit? when expanded > 0)
          ClipRect(
            child: Align(
              alignment: AlignmentDirectional.topStart,
              heightFactor: expanded,
              child: Opacity(
                opacity: expanded,
                child: Padding(
                  padding: const EdgeInsets.only(top: 3),
                  child: text(
                    credit,
                    15,
                    tracking: -.2,
                    color: dim,
                    lines: lines,
                  ),
                ),
              ),
            ),
          ),
      ],
    );
    final heading = Row(
      children: [
        if (mini > 0) SizedBox(width: coverRoom * mini),
        Expanded(
          child: switch (contents) {
            final open? when portrait => Press(
              '$title, $line. ${w.readerContents}',
              open,
              titles,
              radius: 8,
              grow: false,
              feel: true,
            ),
            _ => titles,
          },
        ),
        if (more case final action?)
          surface(
            Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                ?bookmark,
                Builder(
                  builder: (anchor) => circle(
                    w.libraryMore,
                    Icons.more_horiz,
                    () => action(anchor),
                    flat: true,
                    tint: ink,
                  ),
                ),
              ],
            ),
          )
        else if (expanded < .5)
          Opacity(
            opacity: 1 - 2 * expanded,
            child: Row(
              children: [
                PhoneTransport(
                  p.canPause ? w.readerPlaybackPause : w.settingsPlay,
                  p.canPause ? TransportMark.pause : TransportMark.play,
                  p.toggle,
                  mini: true,
                ),
                if (collapse < 1)
                  PhoneTransport(
                    ahead.label,
                    TransportMark.next,
                    () => p.skip(1),
                    mini: true,
                    symbol: ahead.symbol,
                  ),
              ],
            ),
          )
        else if (!cornered) ...[
          ?bookmark,
          SizedBox.square(
            dimension: 44,
            child: WpGlyph(
              Icons.more_horiz,
              size: 23,
              color: ink.withValues(alpha: 2 * expanded - 1),
            ),
          ),
        ],
      ],
    );
    if (expanded == 0) {
      return heading;
    }
    Widget reveal(double start, Widget child) {
      if (lift == 1) return child;
      final at = start + (largeType ? .07 : 0);
      final amount = Interval(
        at,
        at + .07,
        curve: Curves.easeOut,
      ).transform(lift);
      return Opacity(opacity: amount, child: child);
    }

    Widget under(Widget child) =>
        cornered && p is SpokenBook ? GivesWay(p.r, child: child) : child;

    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        heading,
        if (!compact) SizedBox(height: gapY * .46),
        reveal(
          .47,
          under(
            KeepWhole(
              child: ListeningTimeline(
                p,
                key: ObjectKey(p.stretch),
                middle: bookLeft,
                portrait: portrait,
                height: portrait || d.short || d.sidePanels && compact
                    ? 44
                    : compact
                    ? 30
                    : 40,
              ),
            ),
          ),
        ),
        SizedBox(height: gapY),
        reveal(
          .69,
          (cornered ? under : surface)(
            SizedBox(
              width: portrait ? 296 : 320,
              child: Row(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  key(
                    back.label,
                    Icons.fast_rewind_rounded,
                    () => p.skip(-1),
                    symbol: back.symbol,
                  ),
                  Flexible(
                    child: SizedBox(
                      width: d.short || d.panelLayout
                          ? 56
                          : portrait
                          ? 58
                          : 36,
                    ),
                  ),
                  key(
                    p.canPause ? w.readerPlaybackPause : w.settingsPlay,
                    p.canPause ? Icons.pause_rounded : Icons.play_arrow_rounded,
                    p.toggle,
                    play: true,
                  ),
                  Flexible(
                    child: SizedBox(
                      width: d.short || d.panelLayout
                          ? 56
                          : portrait
                          ? 58
                          : 36,
                    ),
                  ),
                  key(
                    ahead.label,
                    Icons.fast_forward_rounded,
                    () => p.skip(1),
                    symbol: ahead.symbol,
                  ),
                ],
              ),
            ),
          ),
        ),
        if (!cornered) ...[
          SizedBox(
            height: d.short
                ? 14
                : compact
                ? 6
                : gapY * 1.2,
          ),
          reveal(
            .86,
            Stack(
              alignment: Alignment.center,
              children: [
                Row(
                  mainAxisAlignment: MainAxisAlignment.spaceBetween,
                  children: [
                    surface(
                      Builder(
                        builder: (anchor) => Press(
                          rate,
                          () => listenSpeed(anchor, p),
                          Container(
                            constraints: const BoxConstraints(minWidth: 48),
                            height: 48,
                            child: Center(
                              child: Padding(
                                padding: const EdgeInsets.symmetric(
                                  horizontal: 10,
                                ),
                                child: FittedBox(
                                  fit: BoxFit.scaleDown,
                                  child: text(
                                    p.rate == 1 ? '1×' : rate,
                                    18,
                                    weight: FontWeight.w600,
                                    lines: 1,
                                    phone: PhoneText.body,
                                  ),
                                ),
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                    if (contents case final showIndex?)
                      surface(
                        circle(
                          w.readerContents,
                          Icons.format_list_bulleted_rounded,
                          showIndex,
                          flat: true,
                          tint: ink,
                        ),
                      )
                    else if (p is SpokenBook)
                      SizedBox.square(
                        dimension: 44,
                        child: WpGlyph(
                          Icons.format_list_bulleted_rounded,
                          color: ink,
                        ),
                      ),
                  ],
                ),
                if (p.sleep != 0) surface(_sleep(p)),
              ],
            ),
          ),
        ],
      ],
    );
  }

  Widget _sleep(HeardBook p) => Builder(
    builder: (anchor) => circle(
      anchor.words.readerListenSleepTimer,
      Icons.bedtime_outlined,
      () => listenSleep(anchor, p, origin: AlignmentDirectional.bottomCenter),
      flat: true,
    ),
  );
}
