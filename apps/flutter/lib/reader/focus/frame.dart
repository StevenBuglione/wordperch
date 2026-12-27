import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/faded_glass.dart';
import '../chapter_reading.dart';
import '../chat/phone_passage.dart';
import '../components.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../live/clear.dart';
import '../page_heading.dart';
import '../page_icons.dart';
import '../page_timeline.dart';
import '../reading_session.dart';
import '../themes/sheet.dart';
import 'chapter_clock.dart';
import 'chapter_turn.dart';
import 'light.dart';
import 'menu.dart';
import 'palette.dart';
import 'phone_frame.dart';
import 'progress.dart';
import 'speed.dart';
import 'stage.dart';
import 'transport.dart';

class FocusFrame extends StatefulWidget {
  const FocusFrame(
    this.session,
    this.book,
    this.r, {
    required this.close,
    required this.busy,
    required this.dock,
    this.extras,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  final VoidCallback close;
  final bool busy;
  final Widget Function({ValueChanged<BuildContext>? display}) dock;
  final List<PlayerAction> Function(BuildContext trigger)? extras;
  @override
  State<FocusFrame> createState() => _FocusFrameState();
}

class _FocusFrameState extends State<FocusFrame> {
  final preview = ValueNotifier<double?>(null);
  bool hidden = false, rulerShown = false;
  final speedKey = GlobalKey();
  final controlsHeight = ValueNotifier(0.0);
  final headingHeight = ValueNotifier(0.0);
  void rulerChanged(bool shown) {
    if (mounted) setState(() => rulerShown = shown);
  }

  double pull = 0;

  @override
  void dispose() {
    preview.dispose();
    controlsHeight.dispose();
    headingHeight.dispose();
    super.dispose();
  }

  Widget dismissible(Widget child) => GestureDetector(
    behavior: HitTestBehavior.translucent,
    onVerticalDragStart: (_) => pull = 0,
    onVerticalDragUpdate: (e) => pull += e.delta.dy,
    onVerticalDragEnd: (_) {
      if (pull > 48) setState(() => hidden = true);
    },
    child: child,
  );

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.r.turns,
    builder: (context, _) => _frame(context),
  );

  Widget _frame(BuildContext context) {
    final r = widget.r, w = context.words;
    final visible = !hidden && !r.playing && !r.turns.active;
    final style = StyleScope.of(context)?.settings.chrome;
    final accessible = !kIsWeb && MediaQuery.accessibleNavigationOf(context);
    final device = displayOf(context);
    final mobile = device.mobile;
    final elapsed = mobile
        ? style?.enabled('focusProgress') ?? true
        : style?.enabled('playerProgress', fallback: false) ?? false;
    final sentence = style?.enabled('sentence', fallback: false) ?? false;
    final handset = mobile;
    final appearance = PhoneFocusStyle.of(context);
    final brightness = appearance?.profile.collection.brightness ?? 100;
    final paint = appearance?.paint;
    final progress = paint?.lit(paint.progress) ?? Colors.white;
    final background = paint?.lit(paint.background) ?? Colors.black;
    final light = background.computeLuminance() > .179;
    final titleInk = light ? Colors.black : Colors.white;
    final contrast =
        MediaQuery.highContrastOf(context) ||
        Tones.of(context) == Tones.contrast;
    return ToneScope(
      light
          ? Tones.paper
          : device.mobile
          ? (contrast ? Tones.contrast : Tones.phoneDark)
          : Tones.dark,
      child: handset
          ? PhoneFocusFrame(
              r,
              busy: widget.busy,
              browser: widget.session.access.browser,
            )
          : LayoutBuilder(
              builder: (c, box) {
                final width = box.maxWidth, height = box.maxHeight;
                final short = height < 510, compact = width < 660;
                final stacked =
                    !short && (width < 520 || height > width && width < 820);
                final slim =
                    height < 620 ||
                    style?.enabled('compactPlayer', fallback: false) == true;
                final margin = short
                    ? 22.0
                    : compact
                    ? onPhone(c, UiEdge.page, 24)
                    : math.min(width * .052, 100.0);
                final side = compact ? 12.0 : margin - 10;
                final bottom = displayOf(c).panelLayout
                    ? 6.0
                    : short
                    ? 8.0
                    : compact
                    ? 16.0
                    : math.min(height * .055, 62.0);
                void display(BuildContext trigger) {
                  if (appearance != null) {
                    r.pause();
                    unawaited(showThemes(trigger, widget.session, r));
                    return;
                  }
                  unawaited(focusMenu(trigger, r, more: false));
                }

                final phone =
                    device.mobile || displayOf(c).readerChrome && width >= 360;
                final largeText =
                    phone &&
                    !short &&
                    MediaQuery.textScalerOf(c).scale(17) > 22;
                Widget plain(Widget child) =>
                    device.mobile ? BesideGlass(child) : child;
                Widget button(Widget child) =>
                    phone ? GlassSurface(child: child) : child;
                final header = Row(
                  children: [
                    button(
                      pageButton(
                        w.clientCloseBook,
                        PageIcon.chevronLeft,
                        widget.close,
                        tint: titleInk,
                      ),
                    ),
                    if (PhoneQuestionSlot.of(c) case final bar?)
                      Expanded(child: bar)
                    else if (short)
                      Expanded(
                        child: widget.dock(display: phone ? display : null),
                      )
                    else if (largeText)
                      Expanded(
                        child: Padding(
                          padding: const EdgeInsets.symmetric(horizontal: 10),
                          child: plain(
                            PageHeading(
                              widget.session,
                              widget.book,
                              r,
                              quiet: false,
                              slim: true,
                              centered: true,
                              foreground: titleInk,
                            ),
                          ),
                        ),
                      )
                    else
                      const Spacer(),
                    button(
                      Builder(
                        builder: (trigger) => pageButton(
                          w.readerChromeMore,
                          PageIcon.ellipsis,
                          () => focusMenu(
                            trigger,
                            r,
                            more: true,
                            extras: [
                              if (mobile) ...[
                                (w.settingsDisplay, () => display(trigger)),
                                ...?widget.extras?.call(trigger),
                              ],
                            ],
                          ),
                          tint: titleInk,
                        ),
                      ),
                    ),
                  ],
                );
                final transport = FocusTransport(
                  r,
                  small: slim || !stacked && width < 820,
                );
                Widget underRuler(Widget child) => !device.mobile
                    ? child
                    : BesideGlass(
                        AnimatedOpacity(
                          opacity: rulerShown ? 0 : 1,
                          duration: motion(context, rulerShown ? 110 : 220),
                          curve: Curves.easeIn,
                          child: child,
                        ),
                      );
                final tools = device.mobile
                    ? underRuler(
                        FocusSpeed(
                          r,
                          key: speedKey,
                          rulerChanged: rulerChanged,
                        ),
                      )
                    : phone && (!short || width >= 650)
                    ? PhonePace(r)
                    : Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          Flexible(child: FocusSpeed(r)),
                          gap(8),
                          Builder(
                            builder: (trigger) => pageButton(
                              w.settingsDisplay,
                              PageIcon.type,
                              () => display(trigger),
                            ),
                          ),
                        ],
                      );
                final heading = PageHeading(
                  widget.session,
                  widget.book,
                  r,
                  quiet: false,
                  slim: slim,
                  stacked: stacked,
                  foreground: titleInk,
                );
                final controls = ProgressControls(
                  r,
                  (toggle, hide) => Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      if (sentence &&
                          !accessible &&
                          !largeText &&
                          height >= (stacked ? 740 : 620))
                        Padding(
                          padding: EdgeInsets.only(bottom: compact ? 20 : 32),
                          child: ConstrainedBox(
                            constraints: const BoxConstraints(maxWidth: 610),
                            child: ValueListenableBuilder<double?>(
                              valueListenable: preview,
                              builder: (c, point, _) => plain(
                                Text(
                                  point == null
                                      ? r.playback.context
                                      : r.contextNear(point),
                                  textAlign: TextAlign.center,
                                  maxLines: 2,
                                  overflow: TextOverflow.ellipsis,
                                  style: type(
                                    compact ? 17 : 21,
                                    book: true,
                                    color: muted,
                                    height: 1.35,
                                  ).copyWith(fontStyle: FontStyle.italic),
                                ),
                              ),
                            ),
                          ),
                        ),
                      if (largeText)
                        Align(
                          alignment: device.mobile
                              ? AlignmentDirectional.centerEnd
                              : Alignment.center,
                          child: tools,
                        )
                      else if (stacked || width < 470) ...[
                        OverflowBar(
                          alignment: MainAxisAlignment.spaceBetween,
                          overflowAlignment: OverflowBarAlignment.end,
                          spacing: slim ? 6 : 12,
                          overflowSpacing: slim ? 6 : 12,
                          children: [
                            IntrinsicWidth(child: plain(heading)),
                            tools,
                          ],
                        ),
                        if (!stacked) plain(transport),
                      ] else
                        Row(
                          children: [
                            Expanded(child: plain(heading)),
                            gap(slim ? 6 : 12),
                            if (device.mobile && short)
                              underRuler(transport)
                            else
                              transport,
                            gap(slim ? 6 : 12),
                            Expanded(
                              child: Align(
                                alignment: Alignment.centerRight,
                                child: tools,
                              ),
                            ),
                          ],
                        ),
                      underRuler(
                        KeepWhole(
                          child: PageTimeline(
                            r,
                            foreground: readableInk(progress, background),
                            showLabel: elapsed,
                            toggleInfo: toggle,
                            hideInfo: hide,
                            onPreview: (v) => preview.value = v,
                          ),
                        ),
                      ),
                      if (stacked) ...[gap(slim ? 6 : 16), transport],
                      if (!short) ...[
                        gap(slim ? 4 : 10),
                        widget.dock(display: phone ? display : null),
                      ],
                    ],
                  ),
                );
                Widget fade(double shown, Widget child) {
                  final time = visible
                      ? (phone ? motion(context, 200) : Duration.zero)
                      : motion(context, 140);
                  final shape = phone ? curve : Curves.linear;
                  return device.mobile
                      ? FadedGlass.towards(
                          shown,
                          duration: time,
                          curve: shape,
                          child: child,
                        )
                      : AnimatedOpacity(
                          opacity: shown,
                          duration: time,
                          curve: shape,
                          child: child,
                        );
                }

                return Stack(
                  fit: StackFit.expand,
                  children: [
                    ChapterTurn(
                      r,
                      ink: titleInk,
                      child: FocusStage(
                        r,
                        preview: preview,
                        controls: controlsHeight,
                        heading: headingHeight,
                        beneath: bottom,
                        toggle: () {
                          if (hidden) {
                            setState(() => hidden = false);
                            return;
                          }
                          r.toggle();
                        },
                      ),
                    ),
                    IgnorePointer(
                      ignoring: !visible,
                      child: ExcludeFocus(
                        excluding: !visible,
                        child: ExcludeSemantics(
                          excluding: !visible,
                          child: fade(
                            visible
                                ? (light ? 1 : brightness.clamp(60, 100) / 100)
                                : 0,
                            Stack(
                              children: [
                                if (!device.mobile)
                                  Positioned.fill(
                                    child: PlayerLight(
                                      widget.session,
                                      widget.book.id,
                                    ),
                                  ),
                                Positioned(
                                  left: side,
                                  right: side,
                                  top: phone
                                      ? 16
                                      : compact || short
                                      ? 8
                                      : 20,
                                  child: KeepClear(
                                    child: Measured(
                                      headingHeight,
                                      child: mobile
                                          ? header
                                          : dismissible(header),
                                    ),
                                  ),
                                ),
                                Positioned(
                                  left: margin,
                                  right: margin,
                                  bottom: bottom,
                                  child: KeepClear(
                                    child: Measured(
                                      controlsHeight,
                                      child: dismissible(controls),
                                    ),
                                  ),
                                ),
                              ],
                            ),
                          ),
                        ),
                      ),
                    ),
                    if (r.playing) ...[
                      Positioned(
                        left: stacked && width < 520 ? 22 : 0,
                        right: stacked && width < 520 ? 22 : 0,
                        bottom: stacked && width < 520 ? 6 : 0,
                        child: IgnorePointer(
                          child: Column(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              if (mobile && elapsed) ...[
                                TweenAnimationBuilder<double>(
                                  tween: Tween(begin: 0, end: 1),
                                  duration: motion(context, 340),
                                  curve: const Interval(.42, 1),
                                  child: ChapterClock(
                                    chapterClock(w, r),
                                    progress,
                                  ),
                                  builder: (_, shown, child) =>
                                      Opacity(opacity: shown, child: child),
                                ),
                                gap(short ? 4 : 9),
                              ],
                              LinearProgressIndicator(
                                semanticsLabel: w.clientChapterProgress,
                                minHeight: stacked && width < 520 ? 3 : 2,
                                value: r.chapterShare,
                                color: progress,
                                backgroundColor: appearance == null
                                    ? glass
                                    : progress.withValues(alpha: .17),
                              ),
                            ],
                          ),
                        ),
                      ),
                      Positioned.fill(
                        child: Semantics(
                          button: true,
                          label: w.readerPlaybackPause,
                          onTap: r.pause,
                        ),
                      ),
                    ],
                    if (widget.busy && !r.turns.active)
                      const Align(
                        alignment: Alignment.topCenter,
                        child: LinearProgressIndicator(),
                      ),
                  ],
                );
              },
            ),
    );
  }
}
