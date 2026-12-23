import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' show lerpDouble;

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/voice_agents.dart';
import '../../domain/spoken_quote.dart';
import '../../kit.dart';
import '../../ui/cover_tint.dart';
import '../../ui/haptics.dart';
import '../../ui/paper_glow.dart';
import '../../ui/settling_text.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../composer/book_tint.dart';
import '../composer/chips.dart';
import '../i18n/language.dart';
import '../voice/live.dart';
import 'live_book.dart';
import 'talk.dart';
import 'voice_mark.dart';
import 'voices.dart';

const endRed = Color(0xffe5352b);

String liveStatus(ReaderStrings words, LiveTalk live) => switch (live.phase) {
  LivePhase.connecting => words.composerConnecting,
  LivePhase.listening => words.composerLiveListening,
  LivePhase.thinking => words.composerThinking,
  LivePhase.speaking => words.composerSpeaking,
  LivePhase.interrupted => words.composerGoAhead,
  LivePhase.muted => words.composerMicOff,
  LivePhase.reconnecting => words.composerReconnecting,
  LivePhase.ended => words.composerEnded,
};

class LiveStage extends StatefulWidget {
  const LiveStage(this.talk, {super.key});
  final LiveTalk talk;

  @override
  State<LiveStage> createState() => _LiveStageState();
}

class _LiveStageState extends State<LiveStage> with TickerProviderStateMixin {
  static const pill = Size(112, 48);
  late final lift = AnimationController(vsync: this);
  late final Ticker ticker = createTicker(_tick);
  final typing = TextEditingController();
  final typed = FocusNode(debugLabel: 'Live typing');
  Duration last = Duration.zero;
  bool wanted = false, writing = false, docked = false, barging = false;
  late bool choosing = talk.asking;
  double loud = 0, bargeUntil = 0, spoken = 0;
  int shownWords = 0;
  final voicesKey = GlobalKey<LiveVoicesState>();
  double sample = 0;
  Offset? held;
  Alignment corner = Alignment.bottomRight;
  Rect origin = Rect.zero;
  ImageProvider? cover;

  LiveTalk get talk => widget.talk;

  @override
  void initState() {
    super.initState();
    talk.addListener(_follow);
    typed.addListener(_typing);
    ticker.start().ignore();
    if (talk.book case final book?) {
      cover = talk.desk.session.lastCover(book.id)?.imageProvider;
      unawaited(
        talk.desk.session.cover(book.id).then((found) {
          if (mounted && found != null) setState(() => cover = found);
        }),
      );
    }
    WidgetsBinding.instance.addPostFrameCallback((_) => _follow());
  }

  @override
  void dispose() {
    talk.removeListener(_follow);
    ticker.dispose();
    lift.dispose();
    typing.dispose();
    typed.dispose();
    super.dispose();
  }

  void _tick(Duration now) {
    final real = ((now - last).inMicroseconds / 1e6).clamp(0.0, 1.0);
    final seconds = math.min(real, .05);
    last = now;
    if (!talk.on.value) return;
    final state = talk.state;
    final heard = _level(state?.input ?? 0);
    _notice(real, state?.input ?? 0);
    _follows(real);
    talk.stage.advance(real);
    talk.motion
      ..still = MediaQuery.disableAnimationsOf(context)
      ..advance(
        seconds,
        choosing
            ? sample > 0
                  ? LivePhase.speaking
                  : LivePhase.connecting
            : barging
            ? LivePhase.interrupted
            : talk.phase,
        input: heard,
        output: choosing ? sample : _level(state?.output ?? 0),
      );
    final home = _home();
    if ((home != null) != docked) setState(() => docked = home != null);
  }

  static double _level(double raw) => ((raw - .34) / .5).clamp(0.0, 1.0);

  void _notice(double seconds, double input) {
    final over =
        talk.phase == LivePhase.speaking && !talk.takesTurns && !talk.muted;
    loud = over && input > .6 ? loud + seconds : 0;
    if (loud > .12) bargeUntil = talk.motion.time + .9;
    final now = over && talk.motion.time < bargeUntil;
    if (now != barging) setState(() => barging = now);
  }

  void _follows(double real) {
    final said = talk.state?.answer?.text ?? '';
    final all = wordsIn(said);
    if (!talk.answering) {
      spoken = 0;
    } else if (talk.phase == LivePhase.speaking) {
      if (talk.talk?.playing ?? false) {
        spoken = math.min(all.toDouble(), spoken + real * 3);
      }
    } else {
      spoken = all.toDouble();
    }
    final next = spoken.ceil();
    if (next != shownWords) setState(() => shownWords = next);
  }

  Rect? _home() => _button() ?? _strip();

  Rect? _strip() {
    for (final at in talk.strips) {
      if (!at.mounted || ModalRoute.of(at)?.isCurrent == false) continue;
      if (!TickerMode.valuesOf(at).enabled) continue;
      if (_bounds(at) case final found?) return found;
    }
    return null;
  }

  Rect? _bounds(BuildContext at) {
    final box = at.findRenderObject();
    final stage = context.findRenderObject();
    if (box is! RenderBox || !box.hasSize || stage is! RenderBox) return null;
    return box.localToGlobal(Offset.zero, ancestor: stage) & box.size;
  }

  Rect? _button() {
    final at = talk.buttonShown.value
        ? talk.talkButton.currentContext
        : talk.writeShown.value
        ? talk.writeButton.currentContext
        : null;
    if (at == null || !at.mounted) return null;
    if (ModalRoute.of(at)?.isCurrent == false) return null;
    return _bounds(at);
  }

  void _follow() {
    if (!mounted) return;
    setState(() {});
    if (talk.expanded == wanted) return;
    wanted = talk.expanded;
    if (!wanted) {
      typed.unfocus();
      if (choosing) unawaited(_leaveVoices());
    }
    unawaited(_glide(wanted ? 1 : 0));
  }

  Future<void> _glide(double to) async {
    final leaving = talk.leaving;
    await lift.animateTo(
      to,
      duration: motion(context, to == 1 ? 520 : 420),
      curve: const Cubic(.32, .72, 0, 1),
    );
    if (mounted && to == 0 && leaving) talk.gone();
  }

  Future<void> _leaveVoices({bool agreed = false}) async {
    final changed = await voicesKey.currentState?.finish() ?? false;
    if (!mounted || !choosing) return;
    setState(() {
      choosing = false;
      sample = 0;
    });
    if (talk.asking && !agreed) return talk.end();
    talk.chosen(changed: changed);
  }

  void _typing() {
    if (!typed.hasFocus && writing) setState(() => writing = false);
  }

  void _pull(DragUpdateDetails event) {
    final tall = MediaQuery.sizeOf(context).height;
    lift.value -= event.delta.dy / (tall * .82);
  }

  void _drop(DragEndDetails event) {
    final speed = event.velocity.pixelsPerSecond.dy;
    if (speed > 520 || speed > -300 && lift.value < .68) {
      Haptics.press();
      talk.minimise();
      if (!wanted) unawaited(_glide(0));
    } else {
      unawaited(_glide(1));
    }
  }

  Rect _resting(Size size, EdgeInsets padding) {
    final area = Rect.fromLTRB(
      14,
      padding.top + 58,
      size.width - 14,
      size.height - math.max(padding.bottom, 12) - 128,
    );
    final at = held;
    if (at != null) return at & pill;
    return corner.inscribe(pill, area);
  }

  void _place(Size size) {
    final at = held;
    if (at == null) return;
    setState(() {
      corner = Alignment(
        at.dx + pill.width / 2 < size.width / 2 ? -1 : 1,
        at.dy + pill.height / 2 < size.height / 2 ? -1 : 1,
      );
      held = null;
    });
  }

  @override
  Widget build(BuildContext context) => BookTint(
    talk.desk.session,
    talk.book?.id,
    (context, tint) => AnimatedBuilder(
      animation: lift,
      builder: (context, _) => _frame(context, tint),
    ),
  );

  Widget _frame(BuildContext context, CoverTint tint) {
    final live = talk;
    if (!live.on.value) return const SizedBox.shrink();
    final view = MediaQuery.of(context);
    final size = view.size;
    final p = lift.value;
    final home = _home();
    final rest = home ?? _resting(size, view.padding);
    if (p == 0) {
      if (home != null || talk.leaving) return const SizedBox.shrink();
      return _pill(context, size, rest);
    }
    final whole = Offset.zero & size;
    final area = Rect.lerp(rest, whole, p)!;
    final corners = p >= 1
        ? 0.0
        : lerpDouble(rest.height / 2, 46, math.min(1, p * 2.4))!;
    final shown = const Interval(.34, .86).transform(p);
    return Stack(
      children: [
        Positioned.fill(
          child: IgnorePointer(
            child: ColoredBox(color: Colors.black.withValues(alpha: .5 * p)),
          ),
        ),
        Positioned.fromRect(
          rect: area,
          child: ClipRRect(
            borderRadius: BorderRadius.circular(corners),
            child: Opacity(
              opacity: const Interval(0, .06).transform(p),
              child: OverflowBox(
                alignment: Alignment.topCenter,
                minWidth: size.width,
                maxWidth: size.width,
                minHeight: size.height,
                maxHeight: size.height,
                child: Transform.scale(
                  scale: lerpDouble(
                    math.max(area.width / size.width, .24),
                    1,
                    shown,
                  ),
                  alignment: Alignment.topCenter,
                  child: _stage(context, tint, live, shown),
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }

  Widget _pill(BuildContext context, Size size, Rect rest) {
    final live = talk;
    final book = talk.book;
    return Stack(
      children: [
        AnimatedPositioned(
          duration: held == null ? motion(context, 360) : Duration.zero,
          curve: const Cubic(.3, 1.2, .4, 1),
          left: rest.left,
          top: rest.top,
          width: pill.width,
          height: pill.height,
          child: TweenAnimationBuilder<double>(
            tween: Tween(begin: .4, end: 1),
            duration: motion(context, 320),
            curve: const Cubic(.3, 1.3, .4, 1),
            builder: (context, t, child) =>
                Transform.scale(scale: t, child: child),
            child: GestureDetector(
              onPanStart: (_) => setState(() => held = rest.topLeft),
              onPanUpdate: (event) =>
                  setState(() => held = held! + event.delta),
              onPanEnd: (_) => _place(size),
              child: GlassSurface(
                child: Press(
                  '${liveStatus(context.words, live)}. ${context.words.composerExpand}',
                  () {
                    Haptics.press();
                    talk.expand();
                  },
                  SizedBox.fromSize(
                    size: pill,
                    child: Row(
                      mainAxisAlignment: MainAxisAlignment.center,
                      children: [
                        if (book != null) ...[
                          CoverThumb(talk.desk.session, book.id, 31),
                          gap(13),
                        ],
                        VoiceMark(talk.motion, Tones.of(context).ink, size: 28),
                      ],
                    ),
                  ),
                  grow: false,
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }

  Widget _stage(
    BuildContext context,
    CoverTint tint,
    LiveTalk live,
    double shown,
  ) {
    final view = MediaQuery.of(context);
    final tone = Tones.of(context);
    final size = view.size;
    final keyboard = view.viewInsets.bottom;
    final large = view.textScaler.scale(1) > 1.3;
    final top = math.max(view.viewPadding.top, 12.0) + 4;
    final bottom = math.max(view.viewPadding.bottom, 14.0);
    final open = !talk.captions && !choosing;
    final roomy = choosing && !large;
    final double tall =
        (keyboard > 0
                ? size.height * .13
                : open || roomy
                ? size.height * (talk.asking ? .27 : .34)
                : large
                ? size.height * .17
                : size.height * .245)
            .clamp(88.0, 340.0);
    final center = keyboard > 0
        ? top + 62 + tall / 2
        : open
        ? size.height * .43
        : top + 74 + tall / 2 + (large ? 0 : size.height * .012);
    final filled = choosing ? null : talk.slots.stage;
    return Material(
      color: tone.navigationCanvas,
      child: Semantics(
        scopesRoute: true,
        namesRoute: true,
        explicitChildNodes: true,
        label: context.words.composerTalk,
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onVerticalDragUpdate: _pull,
          onVerticalDragEnd: _drop,
          onTap: typed.unfocus,
          child: Stack(
            fit: StackFit.expand,
            children: [
              IgnorePointer(
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    BookLight(
                      talk.desk.session,
                      talk.book,
                      const SizedBox.expand(),
                      navigation: true,
                      dim: .1,
                    ),
                    if (tone == Tones.paper) PaperGlow(tint),
                    ColoredBox(
                      color: tone.navigationCanvas.withValues(
                        alpha: (tone == Tones.paper ? .3 : .52) * shown,
                      ),
                    ),
                  ],
                ),
              ),
              if (filled case final fill?)
                Positioned.fill(
                  child: fill(context, talk, (
                    top: top + 56,
                    bottom: keyboard > 0
                        ? keyboard + 74
                        : bottom + (talk.slots.presence == null ? 118 : 178),
                    shown: shown,
                    tint: tint,
                    cover: cover,
                  )),
                )
              else
                AnimatedPositioned(
                  duration: motion(context, 460),
                  curve: const Cubic(.32, .72, 0, 1),
                  left: 0,
                  right: 0,
                  top: center - tall / 2,
                  height: tall,
                  child: Center(
                    child: GestureDetector(
                      onTap: live.phase == LivePhase.speaking
                          ? () {
                              Haptics.press();
                              live.interrupt();
                            }
                          : null,
                      child: Semantics(
                        label: liveStatus(context.words, live),
                        hint: live.phase == LivePhase.speaking
                            ? context.words.composerInterrupt
                            : null,
                        child: TweenAnimationBuilder<double>(
                          tween: Tween(end: tall),
                          duration: motion(context, 460),
                          curve: const Cubic(.32, .72, 0, 1),
                          builder: (context, height, _) => LiveBook(
                            talk.motion,
                            tint: tint,
                            height: height,
                            presence: shown,
                            cover: cover,
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
              Positioned(
                top: top,
                left: 20,
                right: 20,
                child: Opacity(opacity: shown, child: _header(context, live)),
              ),
              if (choosing)
                Positioned(
                  top: center + tall / 2 + 34,
                  left: 0,
                  right: 0,
                  bottom: bottom,
                  child: LiveVoices(
                    talk,
                    key: voicesKey,
                    sounding: (level) => sample = level,
                    start: () => unawaited(_leaveVoices(agreed: true)),
                  ),
                )
              else ...[
                if (filled == null)
                  Positioned(
                    top: center + tall / 2 + (keyboard > 0 ? 16 : 30),
                    left: 24,
                    right: 24,
                    bottom: keyboard > 0 ? keyboard + 74 : bottom + 118,
                    child: Opacity(
                      opacity: shown,
                      child: _words(context, tint, live),
                    ),
                  ),
                Positioned(
                  left: 20,
                  right: 20,
                  bottom: keyboard > 0 ? keyboard + 10 : bottom + 12,
                  child: Opacity(
                    opacity: shown,
                    child: AnimatedSwitcher(
                      duration: motion(context, 220),
                      child: writing
                          ? _field(context, live)
                          : _bottom(context, live),
                    ),
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }

  Widget _header(BuildContext context, LiveTalk live) =>
      MediaQuery.withClampedTextScaling(
        maxScaleFactor: 1.35,
        child: Builder(builder: (context) => _headerRow(context, live)),
      );

  Widget _headerRow(BuildContext context, LiveTalk live) {
    final tone = Tones.of(context);
    return SizedBox(
      height: 48,
      child: Row(
        children: [
          GlassSurface(
            child: circle(
              choosing
                  ? context.words.composerBack
                  : context.words.composerKeepReading,
              choosing ? Icons.arrow_back_ios_new : Icons.expand_more,
              () {
                if (choosing) {
                  unawaited(_leaveVoices());
                } else {
                  talk.minimise();
                }
              },
              flat: true,
              size: 46,
            ),
          ),
          Expanded(
            child: Center(
              child: choosing
                  ? text(
                      context.words.composerYourVoice,
                      17,
                      weight: FontWeight.w600,
                      tracking: -.3,
                    )
                  : talk.voices == null
                  ? text(_named(live), 17, weight: FontWeight.w600, lines: 1)
                  : Press(
                      '${context.words.composerYourVoice}, ${_named(live)}',
                      () {
                        talk.hush();
                        setState(() => choosing = true);
                      },
                      Padding(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 14,
                          vertical: 10,
                        ),
                        child: Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            Flexible(
                              child: text(
                                _named(live),
                                17,
                                weight: FontWeight.w600,
                                tracking: -.3,
                                lines: 1,
                              ),
                            ),
                            gap(5),
                            WpGlyph(
                              Icons.expand_more,
                              size: 15,
                              color: tone.secondary,
                            ),
                          ],
                        ),
                      ),
                      grow: false,
                      radius: 18,
                    ),
            ),
          ),
          if (choosing)
            const SizedBox(width: 46)
          else
            Semantics(
              toggled: talk.captions,
              child: GlassSurface(
                child: circle(
                  context.words.composerCaptions,
                  Icons.closed_caption_outlined,
                  () => talk.showCaptions(on: !talk.captions),
                  flat: true,
                  size: 46,
                  tint: talk.captions ? null : tone.secondary,
                ),
              ),
            ),
        ],
      ),
    );
  }

  Widget _words(BuildContext context, CoverTint tint, LiveTalk live) {
    final tone = Tones.of(context);
    final status = _status(context, live);
    if (!talk.captions) {
      return Align(alignment: Alignment.topCenter, child: status);
    }
    final state = live.state;
    final reader = state?.reader;
    final answer = live.answering ? state?.answer : null;
    final told = spokenQuote(wordsUpTo(answer?.text ?? '', shownWords));
    final title = talk.desk.bookTitle;
    final answering = answer != null;
    final view = MediaQuery.of(context);
    final growth = view.textScaler.scale(1);
    final said = type(
      27,
      book: true,
      optical: true,
      color: tone.ink,
      height: 1.27,
      tracking: -.35,
    );
    final large = MediaQuery(
      data: view.copyWith(
        textScaler: TextScaler.linear(growth > 1.35 ? 1.35 : growth),
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          gap(24),
          if (reader == null &&
              answer == null &&
              live.phase != LivePhase.reconnecting &&
              live.problem == null &&
              live.phase != LivePhase.ended)
            text(
              title == null
                  ? context.words.composerAskAnything
                  : context.words.composerAskAbout(title),
              24,
              weight: FontWeight.w500,
              color: tone.coverCaption,
              height: 1.3,
              tracking: -.5,
              align: TextAlign.center,
            ),
          if (reader != null && reader.text.isNotEmpty)
            SettlingText(
              reader.text,
              style: type(
                answering ? 17 : 24,
                color: answering ? tone.secondary : tone.ink,
                height: 1.3,
                tracking: answering ? -.15 : -.5,
                weight: answering ? FontWeight.w400 : FontWeight.w500,
              ),
            ),
          if (answering)
            AnimatedOpacity(
              opacity: answer.stopped || barging ? .5 : 1,
              duration: motion(context, 240),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  if (told.before.isNotEmpty)
                    Padding(
                      padding: const EdgeInsets.only(top: 16),
                      child: SettlingText(told.before, style: said),
                    ),
                  if (told.quote.isNotEmpty)
                    _Risen(
                      Padding(
                        padding: const EdgeInsets.only(top: 16),
                        child: Press(
                          '${told.quote}. ${context.words.composerKeepReading}',
                          talk.readBook,
                          SettlingText(
                            '“${told.quote}”',
                            style: said.copyWith(
                              color: tone == Tones.paper
                                  ? HSLColor.fromColor(
                                      tint.start,
                                    ).withLightness(.27).toColor()
                                  : HSLColor.fromColor(
                                      tint.end,
                                    ).withLightness(.8).toColor(),
                            ),
                          ),
                          grow: false,
                          radius: 10,
                        ),
                      ),
                    ),
                  if (told.after.isNotEmpty)
                    Padding(
                      padding: const EdgeInsets.only(top: 16),
                      child: SettlingText(told.after, style: said),
                    ),
                ],
              ),
            ),
        ],
      ),
    );
    return Column(
      children: [
        status,
        if (live.takesTurns && live.phase == LivePhase.speaking)
          Padding(
            padding: const EdgeInsets.only(top: 6),
            child: text(
              context.words.composerWaitTurn,
              15,
              color: tone.coverCaption,
              align: TextAlign.center,
              height: 1.3,
            ),
          ),
        Expanded(
          child: LayoutBuilder(
            builder: (context, room) => ShaderMask(
              blendMode: BlendMode.dstIn,
              shaderCallback: LinearGradient(
                begin: Alignment.topCenter,
                end: Alignment.bottomCenter,
                colors: [
                  const Color(0x00000000),
                  const Color(0x00000000),
                  const Color(0xff000000),
                ],
                stops: [0, 4 / room.maxHeight, 26 / room.maxHeight],
              ).createShader,
              child: _Newest(large),
            ),
          ),
        ),
      ],
    );
  }

  Widget _status(BuildContext context, LiveTalk live) {
    final tone = Tones.of(context);
    final problem = switch (live.problem) {
      null => null,
      LiveProblem.microphone => context.words.composerMicDenied,
      LiveProblem.dropped => context.words.composerLost,
      LiveProblem.refused =>
        live.refusal(context.words) ?? context.words.composerLost,
      _ => null,
    };
    final word = barging
        ? context.words.composerGoAhead
        : liveStatus(context.words, live);
    return Semantics(
      liveRegion: true,
      child: AnimatedSwitcher(
        duration: motion(context, 260),
        switchInCurve: const Interval(.45, 1),
        switchOutCurve: const Interval(.55, 1),
        child: KeyedSubtree(
          key: ValueKey(problem ?? word),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              VoiceMark(talk.motion, tone.ink, size: 27),
              gap(9),
              Flexible(
                child: text(
                  problem ?? word,
                  problem == null ? 20 : 17,
                  weight: FontWeight.w600,
                  tracking: -.35,
                  align: TextAlign.center,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _bottom(BuildContext context, LiveTalk live) {
    final presence = talk.slots.presence;
    final controls = _controls(context, live);
    if (presence == null) return controls;
    return Column(
      key: const ValueKey('controls'),
      mainAxisSize: MainAxisSize.min,
      spacing: 14,
      children: [
        Row(
          mainAxisAlignment: MainAxisAlignment.center,
          spacing: 12,
          children: [
            presence(context, talk),
            Flexible(child: _status(context, live)),
          ],
        ),
        controls,
      ],
    );
  }

  Widget _controls(BuildContext context, LiveTalk live) {
    final tone = Tones.of(context);
    final inverse = tone == Tones.paper
        ? Colors.white
        : const Color(0xff101012);
    Widget button(
      String label,
      IconData icon,
      VoidCallback run, {
      bool on = false,
      Color? fill,
    }) {
      final solid = fill ?? (on ? tone.ink : null);
      final face = SizedBox.square(
        dimension: 62,
        child: Center(
          child: WpGlyph(
            icon,
            size: 26,
            color: fill != null
                ? Colors.white
                : on
                ? inverse
                : tone.ink,
          ),
        ),
      );
      return Expanded(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Press(
              label,
              run,
              solid == null
                  ? GlassSurface(child: face)
                  : DecoratedBox(
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        color: solid,
                      ),
                      child: face,
                    ),
              grow: false,
            ),
            gap(7),
            ExcludeSemantics(
              child: GestureDetector(
                onTap: run,
                child: MediaQuery.withClampedTextScaling(
                  maxScaleFactor: 1.4,
                  child: text(label, 14, lines: 1, tracking: -.05),
                ),
              ),
            ),
          ],
        ),
      );
    }

    return Row(
      key: const ValueKey('controls'),
      children: [
        if (live.lost ||
            live.problem == LiveProblem.refused ||
            live.problem == LiveProblem.microphone)
          button(context.words.composerTryAgain, Icons.refresh, live.tryAgain)
        else
          button(
            live.muted
                ? context.words.composerUnmute
                : context.words.composerMute,
            live.muted ? Icons.mic_off_outlined : Icons.mic_none_rounded,
            () {
              Haptics.press();
              live.toggleMute();
            },
            on: live.muted,
          ),
        if (live.canType)
          button(context.words.composerType, Icons.keyboard_outlined, () {
            setState(() => writing = true);
            typed.requestFocus();
          }),
        button(context.words.composerEnd, Icons.close_rounded, () {
          Haptics.commit();
          unawaited(talk.end());
        }, fill: endRed),
      ],
    );
  }

  Widget _field(BuildContext context, LiveTalk live) {
    final tone = Tones.of(context);
    void send() {
      final words = typing.text.trim();
      if (words.isEmpty) return;
      typing.clear();
      typed.unfocus();
      live.type(words);
    }

    return GlassSurface(
      key: const ValueKey('field'),
      radius: 27,
      child: Material(
        type: MaterialType.transparency,
        child: Row(
          children: [
            Expanded(
              child: TextField(
                controller: typing,
                focusNode: typed,
                onSubmitted: (_) => send(),
                onTapOutside: (_) {},
                textCapitalization: TextCapitalization.sentences,
                style: type(17, color: tone.ink),
                cursorColor: tone.accent,
                decoration: InputDecoration(
                  filled: false,
                  isCollapsed: true,
                  contentPadding: const EdgeInsets.fromLTRB(20, 15, 8, 15),
                  border: InputBorder.none,
                  enabledBorder: InputBorder.none,
                  focusedBorder: InputBorder.none,
                  hintText: context.words.composerTypeInstead,
                  hintStyle: type(17, color: tone.secondary),
                ),
              ),
            ),
            Press(
              context.words.composerSend,
              send,
              Padding(
                padding: const EdgeInsets.all(7),
                child: Container(
                  width: 36,
                  height: 36,
                  alignment: Alignment.center,
                  decoration: BoxDecoration(
                    shape: BoxShape.circle,
                    color: tone.ink,
                  ),
                  child: WpGlyph(
                    Icons.arrow_upward,
                    size: 20,
                    color: tone == Tones.paper
                        ? Colors.white
                        : const Color(0xff101012),
                  ),
                ),
              ),
              grow: false,
            ),
          ],
        ),
      ),
    );
  }
}

String _named(LiveTalk live) {
  final agent = live.voices?.offer.current ?? live.agent;
  if (agent == null) return '';
  for (final voice in agent.voices) {
    if (voice.id == agent.voice) return voice.name_;
  }
  return agent.name_;
}

class _Newest extends StatelessWidget {
  const _Newest(this.child);
  final Widget child;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) => SingleChildScrollView(
      reverse: true,
      physics: const NeverScrollableScrollPhysics(),
      child: ConstrainedBox(
        constraints: BoxConstraints(minHeight: box.maxHeight),
        child: Align(alignment: Alignment.topCenter, child: child),
      ),
    ),
  );
}

class _Risen extends StatelessWidget {
  const _Risen(this.child);
  final Widget child;

  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(begin: 0, end: 1),
    duration: motion(context, 720),
    curve: const Cubic(.2, .9, .2, 1),
    builder: (context, t, child) => ClipRect(
      child: Align(
        alignment: Alignment.topCenter,
        heightFactor: t,
        child: Transform.translate(
          offset: Offset(0, -54 * (1 - t)),
          child: Transform.scale(
            scale: .62 + .38 * t,
            alignment: Alignment.topCenter,
            child: Opacity(opacity: t, child: child),
          ),
        ),
      ),
    ),
    child: child,
  );
}
