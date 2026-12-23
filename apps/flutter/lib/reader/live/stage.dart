import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' show lerpDouble;

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/cover_tint.dart';
import '../../ui/haptics.dart';
import '../../ui/paper_glow.dart';
import '../../ui/settling_text.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../composer/book_tint.dart';
import '../composer/chips.dart';
import '../composer/copy.dart';
import 'live_book.dart';
import 'session.dart';
import 'talk.dart';
import 'voice_mark.dart';
import 'voices.dart';

String liveStatus(LiveSession live) => switch (live.phase) {
  LivePhase.connecting => ChatCopy.connecting,
  LivePhase.listening => ChatCopy.liveListening,
  LivePhase.thinking => ChatCopy.thinking,
  LivePhase.speaking => ChatCopy.speaking,
  LivePhase.interrupted => ChatCopy.goAhead,
  LivePhase.muted => ChatCopy.micOff,
  LivePhase.reconnecting => ChatCopy.reconnecting,
  LivePhase.ended => ChatCopy.ended,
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
  bool wanted = false, choosing = false, writing = false, docked = false;
  double sample = 0;
  Offset? held;
  Alignment corner = Alignment.bottomRight;
  Rect origin = Rect.zero;
  ImageProvider? cover;

  LiveTalk get talk => widget.talk;
  LiveSession? get session => talk.session;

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
    final seconds = ((now - last).inMicroseconds / 1e6).clamp(0.0, .05);
    last = now;
    final live = session;
    if (live == null) return;
    talk.motion
      ..still = MediaQuery.disableAnimationsOf(context)
      ..advance(
        seconds,
        choosing
            ? sample > 0
                  ? LivePhase.speaking
                  : LivePhase.connecting
            : talk.leaving
            ? LivePhase.ended
            : live.phase,
        input: live.input.value,
        output: choosing ? sample : live.output.value,
      );
    final home = _button();
    if ((home != null) != docked) setState(() => docked = home != null);
  }

  Rect? _button() {
    if (!talk.buttonShown.value) return null;
    final at = talk.talkButton.currentContext;
    if (at == null || !at.mounted) return null;
    if (ModalRoute.of(at)?.isCurrent == false) return null;
    final box = at.findRenderObject();
    final stage = context.findRenderObject();
    if (box is! RenderBox || !box.hasSize || stage is! RenderBox) return null;
    return box.localToGlobal(Offset.zero, ancestor: stage) & box.size;
  }

  void _follow() {
    if (!mounted) return;
    setState(() {});
    if (talk.expanded == wanted) return;
    wanted = talk.expanded;
    if (!wanted) {
      typed.unfocus();
      choosing = false;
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
    final live = session;
    if (live == null) return const SizedBox.shrink();
    final view = MediaQuery.of(context);
    final size = view.size;
    final p = lift.value;
    final button = _button();
    final rest = button ?? _resting(size, view.padding);
    if (p == 0) {
      if (button != null || talk.leaving) return const SizedBox.shrink();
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
            child: DecoratedBox(
              position: DecorationPosition.foreground,
              decoration: BoxDecoration(
                color:
                    (button == null
                            ? Tones.of(context).navigationCanvas
                            : Tones.of(context).ink)
                        .withValues(
                          alpha: 1 - const Interval(.02, .24).transform(p),
                        ),
              ),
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
    final live = session!;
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
                  '${liveStatus(live)}. ${ChatCopy.expand}',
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
    LiveSession live,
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
                ? size.height * .34
                : large
                ? size.height * .17
                : size.height * .245)
            .clamp(88.0, 340.0);
    final center = keyboard > 0
        ? top + 62 + tall / 2
        : open
        ? size.height * .43
        : top + 74 + tall / 2 + (large ? 0 : size.height * .012);
    return Material(
      color: tone.navigationCanvas,
      child: Semantics(
        scopesRoute: true,
        namesRoute: true,
        explicitChildNodes: true,
        label: ChatCopy.talk,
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
                      dim: .18,
                    ),
                    if (tone == Tones.paper) PaperGlow(tint),
                    ColoredBox(
                      color: tone.navigationCanvas.withValues(
                        alpha: tone == Tones.paper ? .3 : .52,
                      ),
                    ),
                  ],
                ),
              ),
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
                      label: liveStatus(live),
                      hint: live.phase == LivePhase.speaking
                          ? ChatCopy.interrupt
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
                child: _header(context, live),
              ),
              if (choosing)
                Positioned(
                  top: center + tall / 2 + 34,
                  left: 0,
                  right: 0,
                  bottom: bottom,
                  child: LiveVoices(talk, sounding: (level) => sample = level),
                )
              else ...[
                Positioned(
                  top: center + tall / 2 + (keyboard > 0 ? 16 : 30),
                  left: 24,
                  right: 24,
                  bottom: keyboard > 0 ? keyboard + 74 : bottom + 118,
                  child: _words(context, tint, live),
                ),
                Positioned(
                  left: 20,
                  right: 20,
                  bottom: keyboard > 0 ? keyboard + 10 : bottom + 12,
                  child: AnimatedSwitcher(
                    duration: motion(context, 220),
                    child: writing
                        ? _field(context, live)
                        : _controls(context, live),
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }

  Widget _header(BuildContext context, LiveSession live) =>
      MediaQuery.withClampedTextScaling(
        maxScaleFactor: 1.35,
        child: Builder(builder: (context) => _headerRow(context, live)),
      );

  Widget _headerRow(BuildContext context, LiveSession live) {
    final tone = Tones.of(context);
    return SizedBox(
      height: 48,
      child: Row(
        children: [
          GlassSurface(
            child: circle(
              choosing ? ChatCopy.back : ChatCopy.keepReading,
              choosing ? Icons.arrow_back_ios_new : Icons.expand_more,
              () {
                if (choosing) {
                  setState(() => choosing = false);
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
                      ChatCopy.yourVoice,
                      17,
                      weight: FontWeight.w600,
                      tracking: -.3,
                    )
                  : talk.voices == null
                  ? text(live.agent, 17, weight: FontWeight.w600, lines: 1)
                  : Press(
                      '${ChatCopy.yourVoice}, ${live.voice ?? live.agent}',
                      () => setState(() => choosing = true),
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
                                live.voice ?? live.agent,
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
                  ChatCopy.captions,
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

  Widget _words(BuildContext context, CoverTint tint, LiveSession live) {
    final tone = Tones.of(context);
    final problem = switch (live.problem) {
      null => null,
      LiveProblem.microphone => ChatCopy.micDenied,
      _ => ChatCopy.lost,
    };
    final status = Semantics(
      liveRegion: true,
      child: AnimatedSwitcher(
        duration: motion(context, 260),
        switchInCurve: const Interval(.45, 1),
        switchOutCurve: const Interval(.55, 1),
        child: KeyedSubtree(
          key: ValueKey(problem ?? liveStatus(live)),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              VoiceMark(talk.motion, tone.ink, size: 27),
              gap(9),
              Flexible(
                child: text(
                  problem ?? liveStatus(live),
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
    if (!talk.captions) {
      return Align(alignment: Alignment.topCenter, child: status);
    }
    final reader = live.reader, answer = live.answer, cited = live.cited;
    final title = talk.desk.bookTitle;
    final answering = answer != null && answer.text.isNotEmpty;
    final view = MediaQuery.of(context);
    final growth = view.textScaler.scale(1);
    final large = MediaQuery(
      data: view.copyWith(
        textScaler: TextScaler.linear(growth > 1.35 ? 1.35 : growth),
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          gap(18),
          if (reader == null &&
              answer == null &&
              live.phase != LivePhase.reconnecting &&
              live.phase != LivePhase.ended)
            text(
              title == null ? ChatCopy.askAnything : ChatCopy.askAbout(title),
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
          if (cited != null)
            _Risen(
              key: ValueKey(cited.quote),
              Padding(
                padding: const EdgeInsets.only(top: 18),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 5,
                  children: [
                    text(
                      _quoted(cited.quote),
                      21,
                      book: true,
                      height: 1.34,
                      color: tone == Tones.paper
                          ? HSLColor.fromColor(
                              tint.start,
                            ).withLightness(.27).toColor()
                          : HSLColor.fromColor(
                              tint.end,
                            ).withLightness(.8).toColor(),
                    ),
                    if (cited.chapter case final chapter?)
                      Press(
                        '${ChatCopy.chapterName(chapter)}, ${ChatCopy.keepReading}',
                        talk.readBook,
                        Padding(
                          padding: const EdgeInsets.symmetric(vertical: 4),
                          child: text(
                            ChatCopy.chapterName(chapter),
                            15,
                            color: tone.coverCaption,
                          ),
                        ),
                        grow: false,
                      ),
                  ],
                ),
              ),
            ),
          if (answering)
            Padding(
              padding: const EdgeInsets.only(top: 16),
              child: AnimatedOpacity(
                opacity: answer.stopped ? .5 : 1,
                duration: motion(context, 240),
                child: SettlingText(
                  answer.text,
                  style: type(
                    27,
                    book: true,
                    optical: true,
                    color: tone.ink,
                    height: 1.27,
                    tracking: -.35,
                  ),
                ),
              ),
            ),
        ],
      ),
    );
    return Column(
      children: [
        status,
        Expanded(
          child: ShaderMask(
            blendMode: BlendMode.dstIn,
            shaderCallback: const LinearGradient(
              begin: Alignment.topCenter,
              end: Alignment.bottomCenter,
              colors: [Color(0x00000000), Color(0xff000000)],
              stops: [0, .07],
            ).createShader,
            child: _Newest(large),
          ),
        ),
      ],
    );
  }

  Widget _controls(BuildContext context, LiveSession live) {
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
        button(
          live.muted ? ChatCopy.unmute : ChatCopy.mute,
          live.muted ? Icons.mic_off_outlined : Icons.mic_none_rounded,
          () {
            Haptics.press();
            live.mute(on: !live.muted);
          },
          on: live.muted,
        ),
        if (live.canType)
          button(ChatCopy.type, Icons.keyboard_outlined, () {
            setState(() => writing = true);
            typed.requestFocus();
          }),
        button(ChatCopy.end, Icons.close_rounded, () {
          Haptics.commit();
          unawaited(talk.end());
        }, fill: const Color(0xffe5352b)),
      ],
    );
  }

  Widget _field(BuildContext context, LiveSession live) {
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
                  hintText: ChatCopy.typeInstead,
                  hintStyle: type(17, color: tone.secondary),
                ),
              ),
            ),
            Press(
              ChatCopy.send,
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

String _quoted(String words) =>
    words.startsWith(RegExp('[“"‘]')) ? words : '“$words”';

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
  const _Risen(this.child, {super.key});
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
