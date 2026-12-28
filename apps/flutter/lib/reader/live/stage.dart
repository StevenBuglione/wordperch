import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart' show listEquals;
import 'package:material_ui/material_ui.dart';

import '../../data/cover_size.dart';
import '../../data/voice_agents.dart';
import '../../data/voice_wire.dart' show VoicePurpose;
import '../../kit.dart';
import '../../ui/cover_tint.dart';
import '../../ui/faded_glass.dart';
import '../../ui/hand_speed.dart';
import '../../ui/haptics.dart';
import '../composer/book_tint.dart';
import '../i18n/language.dart';
import '../voice/live.dart';
import 'agreement.dart';
import 'backdrop.dart';
import 'beat.dart';
import 'clear.dart';
import 'controls.dart';
import 'field.dart';
import 'orb.dart';
import 'seats.dart';
import 'stage/mount.dart';
import 'talk.dart';
import 'voices.dart';

String liveStatus(ReaderStrings words, LiveTalk live) => switch (live.phase) {
  _ when live.changing => words.voicePickSaving,
  _ when live.voiceKept => words.voicePickKeptPlain,
  _ when live.held => words.liveHeld,
  LivePhase.listening || LivePhase.thinking when live.stage.reading != null =>
    words.liveReading(live.stage.reading),
  LivePhase.connecting => words.composerConnecting,
  LivePhase.listening when live.state?.missed ?? false => words.voiceMissed,
  LivePhase.listening => switch (live.talk?.waitsFor) {
    VoicePurpose.catchUp => words.catchUpSay,
    VoicePurpose.remember => words.catchUpSayFirst,
    null => words.composerLiveListening,
  },
  LivePhase.thinking => words.composerThinking,
  LivePhase.speaking => words.composerSpeaking,
  LivePhase.interrupted => words.composerGoAhead,
  LivePhase.muted when live.wentAway => words.liveWentAway,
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

class _LiveStageState extends State<LiveStage>
    with SingleTickerProviderStateMixin {
  static const pill = Size.square(cornerReach), corner = cornerOrb;
  late final lift = AnimationController(vsync: this);
  late final beat = Beat(_tick, _pace);
  final typing = TextEditingController();
  final typed = FocusNode(debugLabel: 'Live typing');
  bool wanted = false, writing = false, docked = false, barging = false;
  late bool choosing = talk.asking;
  VoiceAgentInfo? agreeing;
  double loud = 0, bargeUntil = 0;
  late final veil = lift.drive(
    CurveTween(curve: const Interval(0, .62, curve: Curves.easeOut)),
  );
  late final shown = lift.drive(CurveTween(curve: const Interval(.42, .92)));
  ({bool raised, bool settled, bool covers, bool grounds}) reach = (
    raised: false,
    settled: false,
    covers: false,
    grounds: false,
  );
  Rect? _lastHome;
  double sample = 0;
  bool fetching = false;
  Offset? held;
  List<Rect> kept = const [], parts = const [];
  Alignment parked = Alignment.bottomRight;
  Rect origin = Rect.zero;
  ImageProvider? cover;

  LiveTalk get talk => widget.talk;

  @override
  void initState() {
    super.initState();
    talk.addListener(_follow);
    typed.addListener(_typing);
    lift.addListener(_reached);
    beat.start();
    if (talk.book case final book?) {
      cover = talk.desk.session.lastCover(book.id)?.imageProvider;
      unawaited(
        talk.desk.session.cover(book.id, CoverSize.tint).then((found) {
          if (mounted && found != null) setState(() => cover = found);
        }),
      );
    }
    WidgetsBinding.instance.addPostFrameCallback((_) => _follow());
  }

  @override
  void dispose() {
    talk.removeListener(_follow);
    ClearRoom.shared.rests(false);
    beat.stop();
    lift.dispose();
    typing.dispose();
    typed.dispose();
    super.dispose();
  }

  void _reached() {
    final now = (
      raised: lift.value > 0,
      settled: lift.value >= 1,
      covers:
          lift.value >= 1 ||
          lift.value >= .62 && lift.status == AnimationStatus.forward && wanted,
      grounds: veil.value > .5,
    );
    if (now == reach) return;
    if (now.covers != reach.covers) talk.cover(whole: now.covers);
    setState(() => reach = now);
  }

  int _pace() {
    final small = docked || lift.value == 0 || talk.stage.opened && !choosing;
    if (small || talk.motion.still) return 30;
    return talk.motion.lively ? 60 : 30;
  }

  bool _tick(Duration since) {
    final real = (since.inMicroseconds / 1e6).clamp(0.0, 1.0);
    final seconds = math.min(real, .05);
    if (!talk.on.value) return true;
    final state = talk.state;
    final heard = _level(state?.input ?? 0);
    _notice(real, state?.input ?? 0);
    talk.stage.advance(real);
    talk.motion.still = MediaQuery.disableAnimationsOf(context);
    talk.motion.wear(talk.colors);
    final moved = talk.motion.advance(
      seconds,
      choosing
          ? sample > 0
                ? LivePhase.speaking
                : fetching
                ? LivePhase.thinking
                : LivePhase.listening
          : talk.changing
          ? LivePhase.connecting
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
          !talk.changing &&
          talk.problem != LiveProblem.dropped &&
          talk.problem != LiveProblem.refused &&
          talk.phase != LivePhase.connecting &&
          talk.phase != LivePhase.reconnecting,
      input: choosing ? 0 : heard,
      output: choosing ? sample : _level(state?.output ?? 0),
    );
    final home = _home();
    if ((home != null) != docked) setState(() => docked = home != null);
    _makeRoom(home);
    return moved;
  }

  void _makeRoom(Rect? home) {
    final resting = home == null && !reach.raised && !talk.leaving;
    ClearRoom.shared.rests(resting);
    if (!resting || held != null) return;
    final stage = context.findRenderObject();
    if (stage is! RenderBox || !stage.attached || !stage.hasSize) return;
    final now = ClearRoom.shared.kept(stage);
    if (listEquals(now, kept)) return;
    setState(() {
      kept = now;
      parts = ClearRoom.shared.parts(stage);
    });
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

  Rect? _home() => reach.covers ? _lastHome : _lastHome = _button() ?? _strip();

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
    if (box is! RenderBox || stage is! RenderBox) return null;
    if (!box.attached || !stage.attached || !box.hasSize) return null;
    return box.localToGlobal(Offset.zero, ancestor: stage) & box.size;
  }

  Rect? _button() {
    final at = talk.buttonShown.value ? talk.talkButton.currentContext : null;
    if (at == null || !at.mounted) return null;
    if (ModalRoute.of(at)?.isCurrent == false) return null;
    return _bounds(at);
  }

  void _follow() {
    if (!mounted) return;
    setState(() {});
    if (talk.expanded == wanted) return;
    _home();
    wanted = talk.expanded;
    if (!wanted) {
      typed.unfocus();
      if (choosing) _leaveVoices();
    }
    unawaited(_glide(wanted ? 1 : 0));
  }

  Future<void> _glide(double to) async {
    final leaving = talk.leaving;
    await lift.animateTo(
      to,
      duration: MediaQuery.disableAnimationsOf(context)
          ? const Duration(milliseconds: 180)
          : Duration(milliseconds: to == 1 ? 760 : 520),
      curve: to == 1
          ? const Cubic(.42, .08, .08, 1)
          : const Cubic(.32, .72, 0, 1),
    );
    if (mounted && to == 0 && leaving) talk.gone();
  }

  void _leaveVoices({bool agreed = false}) {
    if (!choosing) return;
    setState(() {
      choosing = fetching = false;
      agreeing = null;
      sample = 0;
    });
    if (talk.asking && !agreed) return unawaited(talk.end());
    unawaited(talk.chosen());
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
    const halo = (cornerReach - cornerOrb) / 2;
    final (left, right) = (padding.left - halo, padding.right - halo);
    final area = Rect.fromLTRB(
      math.max(14, left),
      padding.top + 58,
      size.width - math.max(14, right),
      size.height - math.max(padding.bottom, 12) - 128,
    );
    final at = held;
    if (at != null) return at & pill;
    return ClearRoom.place(
      parked.inscribe(pill, area),
      kept,
      parts,
      top: padding.top,
      bottom: size.height - padding.bottom,
      left: math.max(4, left),
      right: size.width - math.max(4, right),
    );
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
    key: ValueKey(talk.book?.id),
    _frame,
  );

  Widget _frame(BuildContext context, CoverTint tint) {
    final live = talk;
    if (!live.on.value) return const SizedBox.shrink();
    final view = MediaQuery.of(context);
    final size = view.size;
    if (!reach.raised) {
      final home = _home();
      final rest = home ?? _resting(size, view.padding);
      if (home != null || talk.leaving) return const SizedBox.shrink();
      return _pill(context, tint, size, rest);
    }
    return Stack(
      fit: StackFit.expand,
      children: [
        BlockSemantics(
          blocking: wanted,
          child: ExcludeSemantics(
            excluding: !reach.settled && !wanted,
            child: _stage(context, tint, live),
          ),
        ),
      ],
    );
  }

  Rect _seat() {
    final view = MediaQuery.of(context);
    final rest = _lastHome ?? _resting(view.size, view.padding);
    final round = _lastHome != null && (rest.width - rest.height).abs() < 1;
    final side = math.min(rest.shortestSide, round ? pageOrb : corner);
    return Rect.fromCenter(center: rest.center, width: side, height: side);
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
            child: HandDetector(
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
                Center(child: LiveOrb(talk.motion, size: cornerOrb)),
                grow: false,
              ),
            ),
          ),
        ),
      ],
    );
  }

  Rect _orb(LiveSeats seats, double top, double bottom, double keyboard) {
    final size = seats.page;
    if (writing) {
      return LiveField.orb(
        seats.lineSide(LiveField.side),
        size.height - _beneath(bottom, keyboard),
      );
    }
    if (talk.stage.opened && !choosing) {
      return seats.corner(bottom);
    }
    final wide = agreeing != null
        ? 84.0
        : choosing
        ? (size.height * .19).clamp(96.0, 206.0)
        : centreOrb(size.height);
    return Rect.fromCenter(
      center: choosing
          ? Offset(size.width / 2, top + 76 + wide / 2)
          : seats.orb.center,
      width: wide,
      height: wide,
    );
  }

  static double _beneath(double bottom, double keyboard) =>
      keyboard > 0 ? keyboard + 10 : bottom + 12;

  String? _problem(BuildContext context) => switch (talk.problem) {
    LiveProblem.microphone => context.words.composerMicDenied,
    LiveProblem.unopened => context.words.composerMicFailed,
    LiveProblem.dropped =>
      talk.stopped(context.words) ?? context.words.composerLost,
    LiveProblem.refused =>
      talk.refusal(context.words) ?? context.words.composerLost,
    _ => null,
  };

  Widget _stage(BuildContext context, CoverTint tint, LiveTalk live) {
    final view = MediaQuery.of(context);
    final size = view.size;
    final keyboard = view.viewInsets.bottom;
    final top = math.max(view.viewPadding.top, 12.0) + 4;
    final bottom = math.max(view.viewPadding.bottom, 14.0);
    final seats = LiveSeats(size, view.viewPadding);
    final orb = _orb(seats, top, bottom, keyboard);
    final words = seats.words;
    return Material(
      type: MaterialType.transparency,
      child: Semantics(
        scopesRoute: true,
        namesRoute: true,
        explicitChildNodes: true,
        label: context.words.composerTalk,
        child: HandDetector(
          behavior: HitTestBehavior.opaque,
          excludeFromSemantics: true,
          onVerticalDragUpdate: _pull,
          onVerticalDragEnd: _drop,
          onTap: typed.unfocus,
          child: Stack(
            fit: StackFit.expand,
            children: [
              RepaintBoundary(
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    IgnorePointer(
                      child: FadeTransition(
                        opacity: veil,
                        child: LiveBackdrop(
                          talk.desk.session,
                          talk.book,
                          tint: tint,
                          cover: cover,
                          grounds: reach.grounds,
                        ),
                      ),
                    ),
                    AnimatedSwitcher(
                      duration: motion(context, 300),
                      switchInCurve: const Interval(
                        .35,
                        1,
                        curve: Curves.easeOut,
                      ),
                      switchOutCurve: const Interval(
                        .45,
                        1,
                        curve: Curves.easeIn,
                      ),
                      layoutBuilder: (now, before) => Stack(
                        fit: StackFit.expand,
                        children: [...before, ?now],
                      ),
                      transitionBuilder: FadedGlass.between,
                      child: choosing
                          ? _voices(context, orb, top, bottom, shown)
                          : LiveArea(talk, (
                              top: top + 14,
                              bottom: keyboard > 0
                                  ? keyboard + 74
                                  : bottom + 12,
                              shown: shown,
                              tint: tint,
                              cover: cover,
                              seats: seats,
                              words: writing && seats.sideways
                                  ? Rect.fromLTRB(
                                      words.left,
                                      top + 8,
                                      size.width - words.left,
                                      words.bottom,
                                    )
                                  : words,
                            )),
                    ),
                  ],
                ),
              ),
              if (writing)
                Positioned(
                  left: seats.lineSide(LiveField.side),
                  right: seats.lineSide(LiveField.side),
                  bottom: _beneath(bottom, keyboard),
                  child: LiveField(typing, typed, live.type),
                ),
              Positioned.fill(
                child: LiveControls(
                  talk,
                  orb: orb,
                  seats: seats,
                  seat: _seat,
                  lift: lift,
                  status: barging
                      ? context.words.composerGoAhead
                      : liveStatus(context.words, live),
                  problem: _problem(context),
                  voice: _named(live),
                  choose: talk.voices == null
                      ? null
                      : () {
                          talk.choose();
                          setState(() => choosing = true);
                        },
                  write: () {
                    setState(() => writing = true);
                    typed.requestFocus();
                  },
                  foldable: !choosing && !writing && wanted,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _voices(
    BuildContext context,
    Rect orb,
    double top,
    double bottom,
    Animation<double> shown,
  ) => KeyedSubtree(
    key: const ValueKey('voices'),
    child: FadedGlass.over(
      shown,
      Stack(
        children: [
          Positioned(
            top: top + 52,
            left: 0,
            right: 0,
            bottom: bottom,
            child: switch (agreeing) {
              final agent? => Padding(
                padding: EdgeInsets.only(top: orb.bottom + 14 - top - 52),
                child: LiveAgreement(
                  talk,
                  agent,
                  () => setState(() => agreeing = null),
                ),
              ),
              null => BesideGlass(
                LiveVoices(
                  talk,
                  above: orb.bottom + 30 - top - 52,
                  feel: (level, {required waiting}) {
                    sample = level;
                    fetching = waiting;
                  },
                  start: () => _leaveVoices(agreed: true),
                  agree: (agent) => setState(() => agreeing = agent),
                ),
              ),
            },
          ),
          Positioned(top: top, left: 20, right: 20, child: _choosing(context)),
        ],
      ),
    ),
  );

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
                agreeing == null
                    ? _leaveVoices
                    : () => setState(() => agreeing = null),
                flat: true,
                size: 46,
              ),
            ),
            Expanded(
              child: Center(
                child: BesideGlass(
                  text(
                    context.words.composerYourVoice,
                    17,
                    weight: FontWeight.w600,
                    tracking: -.3,
                  ),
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
    if (voice.id == agent.voice) return '${voice.name_} · ${agent.name_}';
  }
  return agent.name_;
}
