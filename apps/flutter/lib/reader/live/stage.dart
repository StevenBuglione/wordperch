import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' show lerpDouble;

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/voice_agents.dart';
import '../../kit.dart';
import '../../ui/cover_tint.dart';
import '../../ui/haptics.dart';
import '../../ui/paper_glow.dart';
import '../artwork.dart';
import '../composer/book_tint.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../voice/live.dart';
import 'controls.dart';
import 'field.dart';
import 'orb.dart';
import 'stage/mount.dart';
import 'talk.dart';
import 'voices.dart';

String liveStatus(ReaderStrings words, LiveTalk live) => switch (live.phase) {
  LivePhase.listening || LivePhase.thinking when live.stage.reading != null =>
    words.liveReading(live.stage.reading),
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
  static const pill = Size.square(cornerReach), corner = cornerOrb;
  late final lift = AnimationController(vsync: this);
  late final Ticker ticker = createTicker(_tick);
  final typing = TextEditingController();
  final typed = FocusNode(debugLabel: 'Live typing');
  Duration last = Duration.zero;
  bool wanted = false, writing = false, docked = false, barging = false;
  late bool choosing = talk.asking;
  double loud = 0, bargeUntil = 0;
  final voicesKey = GlobalKey<LiveVoicesState>();
  double sample = 0;
  Offset? held;
  Alignment parked = Alignment.bottomRight;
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
            : talk.phase == LivePhase.listening &&
                  talk.stage.reading != null &&
                  heard < .12
            ? LivePhase.thinking
            : talk.phase,
        muted:
            talk.muted &&
            !choosing &&
            talk.problem != LiveProblem.dropped &&
            talk.problem != LiveProblem.refused &&
            talk.phase != LivePhase.connecting &&
            talk.phase != LivePhase.reconnecting,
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
    return parked.inscribe(pill, area);
  }

  void _place(Size size) {
    final at = held;
    if (at == null) return;
    setState(() {
      parked = Alignment(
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
      return _pill(context, tint, size, rest);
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

  Widget _pill(BuildContext context, CoverTint tint, Size size, Rect rest) {
    final live = talk;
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
              child: Press(
                '${liveStatus(context.words, live)}. ${context.words.composerExpand}',
                () {
                  Haptics.press();
                  talk.expand();
                },
                Center(
                  child: LiveOrb(talk.motion, tint: tint, size: cornerOrb),
                ),
                grow: false,
              ),
            ),
          ),
        ),
      ],
    );
  }

  Rect _orb(Size size, double top, double bottom, double keyboard) {
    if (writing && keyboard > 0) {
      return Rect.fromLTWH(
        size.width - 16 - 50,
        size.height - keyboard - 12 - 50,
        50,
        50,
      );
    }
    if (talk.stage.opened && !choosing) {
      return Rect.fromLTWH(
        size.width - 22 - corner,
        size.height - bottom - 12 - corner,
        corner,
        corner,
      );
    }
    final wide = choosing
        ? (size.height * .19).clamp(96.0, 206.0)
        : centreOrb(size.height);
    return Rect.fromCenter(
      center: Offset(
        size.width / 2,
        choosing ? top + 76 + wide / 2 : size.height * .38,
      ),
      width: wide,
      height: wide,
    );
  }

  String? _problem(BuildContext context) => switch (talk.problem) {
    LiveProblem.microphone => context.words.composerMicDenied,
    LiveProblem.dropped => context.words.composerLost,
    LiveProblem.refused =>
      talk.refusal(context.words) ?? context.words.composerLost,
    _ => null,
  };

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
    final top = math.max(view.viewPadding.top, 12.0) + 4;
    final bottom = math.max(view.viewPadding.bottom, 14.0);
    final orb = _orb(size, top, bottom, keyboard);
    final style = StyleScope.of(context);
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
              if (choosing) ...[
                Positioned(
                  top: top,
                  left: 20,
                  right: 20,
                  child: Opacity(opacity: shown, child: _choosing(context)),
                ),
                Positioned(
                  top: orb.bottom + 34,
                  left: 0,
                  right: 0,
                  bottom: bottom,
                  child: LiveVoices(
                    talk,
                    key: voicesKey,
                    sounding: (level) => sample = level,
                    start: () => unawaited(_leaveVoices(agreed: true)),
                  ),
                ),
              ] else
                Positioned.fill(
                  child: LiveArea(talk, (
                    top: top + 14,
                    bottom: keyboard > 0 ? keyboard + 74 : bottom + 12,
                    shown: shown,
                    tint: tint,
                    cover: cover,
                    orb: Rect.fromCenter(
                      center: Offset(size.width / 2, size.height * .38),
                      width: orb.width,
                      height: centreOrb(size.height),
                    ),
                  )),
                ),
              Positioned.fill(
                child: Opacity(
                  opacity: shown,
                  child: LiveControls(
                    talk,
                    tint: tint,
                    orb: orb,
                    status: barging
                        ? context.words.composerGoAhead
                        : liveStatus(context.words, live),
                    problem: _problem(context),
                    voice: _named(live),
                    choose: talk.voices == null
                        ? null
                        : () {
                            talk.hush();
                            setState(() => choosing = true);
                          },
                    write: () {
                      setState(() => writing = true);
                      typed.requestFocus();
                    },
                    foldable: !choosing && !writing && wanted,
                    introduce: !(style?.settings.metLive ?? true),
                    met: () => style?.change((s) => s.meetLive()),
                  ),
                ),
              ),
              if (writing)
                Positioned(
                  left: 16,
                  right: 16 + 50 + 10,
                  bottom: keyboard > 0 ? keyboard + 10 : bottom + 12,
                  child: LiveField(typing, typed, live.type),
                ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _choosing(BuildContext context) => MediaQuery.withClampedTextScaling(
    maxScaleFactor: 1.35,
    child: Builder(
      builder: (context) => SizedBox(
        height: 48,
        child: Row(
          children: [
            GlassSurface(
              child: circle(
                context.words.composerBack,
                Icons.arrow_back_ios_new,
                () => unawaited(_leaveVoices()),
                flat: true,
                size: 46,
              ),
            ),
            Expanded(
              child: Center(
                child: text(
                  context.words.composerYourVoice,
                  17,
                  weight: FontWeight.w600,
                  tracking: -.3,
                ),
              ),
            ),
            const SizedBox(width: 46),
          ],
        ),
      ),
    ),
  );
}

String _named(LiveTalk live) {
  final agent = live.voices?.offer.current ?? live.agent;
  if (agent == null) return '';
  for (final voice in agent.voices) {
    if (voice.id == agent.voice) return voice.name_;
  }
  return agent.name_;
}
