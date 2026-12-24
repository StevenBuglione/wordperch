import 'package:material_ui/material_ui.dart';
import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/glass_menu.dart';
import '../ui/phone_transport.dart';
import '../ui/wp_glyph.dart';
import 'i18n/language.dart';
import 'listen_controller.dart';
import 'listen_options.dart';
import 'listening_timeline.dart';
import 'live/clear.dart';
import 'page_modes.dart';

class ListeningControls extends StatelessWidget {
  const ListeningControls(
    this.player, {
    required this.title,
    required this.more,
    required this.contents,
    required this.short,
    required this.gapY,
    this.bookmark,
    this.lift = 1,
    super.key,
  }) : expanded = 1,
       collapse = 0;

  const ListeningControls.lifting(
    this.player, {
    required this.title,
    required this.short,
    required this.gapY,
    required this.expanded,
    required this.lift,
    required this.collapse,
    required bool hasBookmarks,
    super.key,
  }) : more = null,
       contents = null,
       bookmark = hasBookmarks ? const SizedBox.square(dimension: 44) : null;
  final double expanded, collapse, lift;
  final ListenController player;
  final String title;
  final ValueChanged<BuildContext>? more;
  final VoidCallback? contents;
  final bool short;
  final double gapY;
  final Widget? bookmark;

  @override
  Widget build(BuildContext context) {
    final w = context.words, p = player, ink = Tones.of(context).ink;
    final dim = ink.withValues(alpha: .77);
    final fast = motion(context, 180);
    final d = displayOf(context);
    final compact = short || MediaQuery.sizeOf(context).height < 480;
    final portrait = d.mobile && !d.short && !compact;
    Widget key(
      String label,
      IconData icon,
      VoidCallback run, {
      bool play = false,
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
            size: portrait ? (play ? 46 : 38) : null,
          )
        : Press(
            label,
            run,
            SizedBox.square(
              dimension: compact ? 50 : 60,
              child: Center(
                child: AnimatedSwitcher(
                  duration: fast,
                  child: Icon(
                    icon,
                    key: ValueKey(icon),
                    size: play ? 54 : 42,
                    color: ink,
                  ),
                ),
              ),
            ),
          );
    final rate = '${p.rate.toStringAsFixed(1)}×';
    final mini = 1 - expanded;
    Widget surface(Widget child) =>
        d.readerChrome ? GlassSurface(overArtwork: true, child: child) : child;
    final heading = Row(
      children: [
        if (mini > 0) SizedBox(width: 42 * mini),
        Expanded(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              text(
                title,
                onPhone(context, 20, portrait ? 20 : 19) -
                    (2 + collapse) * mini,
                weight: expanded > .5 ? FontWeight.w600 : FontWeight.w500,
                tracking: -.45 + .15 * mini,
                height: 1.26 - .11 * mini,
                lines: 1,
              ),
              if (expanded > .5 ||
                  MediaQuery.textScalerOf(context).scale(1) < 1.35)
                text(
                  w.libraryChapter(p.r.section + 1),
                  onPhone(context, 17, portrait ? 19 : 18) -
                      (onPhone(context, 0, 2) + collapse) * mini,
                  tracking: -.35,
                  height: 1.26 - .11 * mini,
                  color: Color.lerp(dim, ink, mini)!,
                  lines: 1,
                ),
            ],
          ),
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
                    w.clientNextSentence,
                    TransportMark.next,
                    () => p.skip(1),
                    mini: true,
                  ),
              ],
            ),
          )
        else ...[
          ?bookmark,
          SizedBox.square(
            dimension: 44,
            child: Icon(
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
    final largeType = MediaQuery.textScalerOf(context).scale(1) > 1.28;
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

    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        heading,
        if (!compact) SizedBox(height: gapY * .46),
        reveal(
          .47,
          KeepWhole(
            child: ListeningTimeline(
              p,
              key: ObjectKey(p.track),
              portrait: portrait,
              height: portrait || d.short || d.sidePanels && compact
                  ? 44
                  : compact
                  ? 30
                  : 40,
            ),
          ),
        ),
        SizedBox(height: gapY),
        reveal(
          .69,
          surface(
            SizedBox(
              width: portrait ? 268 : 320,
              child: Row(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  key(
                    w.clientPreviousSentence,
                    Icons.fast_rewind_rounded,
                    () => p.skip(-1),
                  ),
                  Flexible(
                    child: SizedBox(
                      width: d.short || d.panelLayout
                          ? 56
                          : portrait
                          ? 30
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
                          ? 30
                          : 36,
                    ),
                  ),
                  key(
                    w.clientNextSentence,
                    Icons.fast_forward_rounded,
                    () => p.skip(1),
                  ),
                ],
              ),
            ),
          ),
        ),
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
                          constraints: BoxConstraints(
                            minWidth: 48,
                            maxWidth: portrait ? 68 : double.infinity,
                          ),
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
                  else
                    SizedBox.square(
                      dimension: 44,
                      child: Icon(
                        Icons.format_list_bulleted_rounded,
                        color: ink,
                      ),
                    ),
                ],
              ),
              if (portrait)
                LayoutBuilder(
                  builder: (anchor, bounds) => ConstrainedBox(
                    constraints: BoxConstraints(
                      maxWidth: (bounds.maxWidth - 148).clamp(102, 162),
                    ),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Flexible(child: _ListenMode(p)),
                        if (p.sleep != 0) const SizedBox(width: 6),
                        if (p.sleep != 0) surface(_sleep(p, anchor)),
                      ],
                    ),
                  ),
                )
              else if (p.sleep != 0)
                surface(_sleep(p, null)),
            ],
          ),
        ),
      ],
    );
  }

  Widget _sleep(ListenController p, BuildContext? row) => Builder(
    builder: (anchor) => circle(
      anchor.words.readerListenSleepTimer,
      Icons.bedtime_outlined,
      () => listenSleep(
        row ?? anchor,
        p,
        origin: AlignmentDirectional.bottomCenter,
      ),
      flat: true,
    ),
  );
}

class _ListenMode extends StatelessWidget {
  const _ListenMode(this.player);
  final ListenController player;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return GlassSurface(
      overArtwork: true,
      child: Press(
        w.clientReadingMode,
        () async {
          await showGlassPopover<void>(
            context,
            dismiss: MaterialLocalizations.of(context).modalBarrierDismissLabel,
            origin: AlignmentDirectional.center,
            width: 316,
            builder: (menu) => Padding(
              padding: const EdgeInsets.all(5),
              child: PageModes(
                player.r,
                () => Navigator.pop(menu),
                embedded: true,
              ),
            ),
          );
        },
        SizedBox(
          width: 108,
          height: 48,
          child: Center(
            child: FittedBox(
              fit: BoxFit.scaleDown,
              child: Row(
                mainAxisSize: MainAxisSize.min,
                spacing: 4,
                children: [
                  text(
                    w.settingsListen,
                    16,
                    bold: true,
                    lines: 1,
                    phone: PhoneText.body,
                  ),
                  const WpGlyph(Icons.expand_more, size: 17),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
