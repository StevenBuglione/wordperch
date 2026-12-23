import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../approval/provider_mark.dart';
import '../../data/voice_agents.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../voice/sampler.dart';
import '../voice/scope.dart';
import 'talk.dart';

class LiveVoices extends StatefulWidget {
  const LiveVoices(
    this.talk, {
    required this.sounding,
    required this.start,
    super.key,
  });
  final LiveTalk talk;
  final ValueChanged<double> sounding;
  final VoidCallback start;

  @override
  State<LiveVoices> createState() => LiveVoicesState();
}

class LiveVoicesState extends State<LiveVoices> {
  late final VoiceDesk desk = widget.talk.voices!;
  late VoiceAgentInfo? agent = desk.offer.current;
  late int page = _of(agent?.voice);
  late PageController pages = _controller();
  late final sampler = VoiceSampler(desk, () => voiceAudio(context));
  Timer? settling, pulse;
  final clock = Stopwatch()..start();
  bool failed = false, changed = false;

  List<SpeechVoice> get voices => agent?.voices ?? const [];

  int _of(String? id) =>
      math.max(0, voices.indexWhere((voice) => voice.id == id));

  PageController _controller() =>
      PageController(initialPage: page, viewportFraction: .43);

  @override
  void initState() {
    super.initState();
    sampler.addListener(_sampled);
    WidgetsBinding.instance.addPostFrameCallback((_) => _hear());
  }

  @override
  void dispose() {
    settling?.cancel();
    pulse?.cancel();
    sampler
      ..removeListener(_sampled)
      ..dispose();
    widget.sounding(0);
    pages.dispose();
    super.dispose();
  }

  void _sampled() {
    pulse?.cancel();
    if (sampler.playing == null) {
      widget.sounding(0);
      return;
    }
    pulse = Timer.periodic(const Duration(milliseconds: 33), (_) {
      final at = clock.elapsedMilliseconds / 1000;
      widget.sounding(
        .3 + .3 * math.sin(at * 9).abs() + .25 * math.sin(at * 3.1).abs(),
      );
    });
  }

  void _hear() {
    final now = agent;
    if (!mounted || now == null || now.samples != true) return;
    if (now.allowed == false || voices.isEmpty) return;
    unawaited(
      sampler.hear(
        now,
        voices[page].id,
        Localizations.localeOf(context).toLanguageTag(),
      ),
    );
  }

  bool get asks => agent?.allowed == false;

  Future<bool> finish() async {
    if (settling?.isActive ?? false) {
      settling!.cancel();
      await _use();
    }
    return changed;
  }

  Future<void> _begin() async {
    settling?.cancel();
    await _use(agreed: true);
    if (mounted && !failed) widget.start();
  }

  void _arrived(int next) {
    Haptics.select();
    setState(() => page = next);
    settling?.cancel();
    sampler.stop();
    settling = Timer(const Duration(milliseconds: 380), () {
      _hear();
      unawaited(_use());
    });
  }

  Future<void> _use({bool agreed = false}) async {
    final now = agent;
    if (now == null || asks && !agreed) return;
    final voice = voices.isEmpty ? null : voices[page];
    try {
      await desk.change(now, allowed: true, voice: voice?.id);
      changed = true;
      if (mounted && failed) setState(() => failed = false);
    } on Object catch (_) {
      if (mounted) setState(() => failed = true);
    }
  }

  void _switch(VoiceAgentInfo next) {
    if (next.connectable) return unawaited(widget.talk.signIn());
    if (next.id == agent?.id || next.problem != null) return;
    Haptics.select();
    sampler.stop();
    final old = pages;
    setState(() {
      agent = next;
      page = _of(next.voice);
      pages = _controller();
    });
    WidgetsBinding.instance.addPostFrameCallback((_) => old.dispose());
    unawaited(_use().then((_) => _hear()));
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final scale = MediaQuery.textScalerOf(context).scale(1);
    return Column(
      children: [
        SizedBox(
          height: 46 + 62 * math.min(scale, 2),
          child: voices.isEmpty
              ? Center(
                  child: text(
                    agent?.name_ ?? '',
                    34,
                    weight: FontWeight.w700,
                    tracking: -.9,
                    lines: 1,
                  ),
                )
              : PageView.builder(
                  key: ValueKey(agent?.id),
                  controller: pages,
                  onPageChanged: _arrived,
                  itemCount: voices.length,
                  itemBuilder: _voice,
                ),
        ),
        if (failed)
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 24),
            child: text(context.words.composerLost, 15, color: muted),
          ),
        Expanded(
          child: Align(
            alignment: Alignment.bottomCenter,
            child: ListView(
              shrinkWrap: true,
              padding: const EdgeInsets.symmetric(horizontal: 24),
              children: [
                for (final (i, each) in desk.offer.agents.indexed) ...[
                  if (i > 0)
                    Padding(
                      padding: const EdgeInsetsDirectional.only(start: 40),
                      child: SizedBox(
                        height: .6,
                        child: ColoredBox(
                          color: tone.ink.withValues(alpha: .14),
                        ),
                      ),
                    ),
                  _agent(context, each),
                ],
                if (desk.offer.agents.length == 1)
                  Padding(
                    padding: const EdgeInsets.only(top: 10, left: 40),
                    child: text(
                      context.words.composerOneVoiceService,
                      14.5,
                      color: tone.coverCaption,
                      height: 1.3,
                    ),
                  ),
              ],
            ),
          ),
        ),
        if (asks || widget.talk.asking)
          Padding(
            padding: const EdgeInsets.fromLTRB(24, 14, 24, 4),
            child: Press(
              context.words.composerStartTalking,
              () => unawaited(_begin()),
              Container(
                constraints: const BoxConstraints(minHeight: 54),
                alignment: Alignment.center,
                decoration: BoxDecoration(
                  color: tone.ink,
                  borderRadius: BorderRadius.circular(27),
                ),
                child: text(
                  context.words.composerStartTalking,
                  18,
                  weight: FontWeight.w600,
                  color: tone == Tones.paper
                      ? Colors.white
                      : const Color(0xff101012),
                ),
              ),
              grow: false,
            ),
          ),
        gap(8),
      ],
    );
  }

  Widget _voice(BuildContext context, int i) {
    final voice = voices[i];
    return AnimatedBuilder(
      animation: pages,
      builder: (context, child) {
        final at = pages.hasClients && pages.position.haveDimensions
            ? pages.page!
            : page.toDouble();
        final away = (at - i).abs().clamp(0.0, 1.0);
        return Transform.scale(
          scale: 1 - .34 * away,
          child: Opacity(opacity: 1 - .66 * away, child: child),
        );
      },
      child: Press(
        [voice.name_, ?voice.description].join(', '),
        () {
          if (i == page) return _hear();
          unawaited(
            pages.animateToPage(
              i,
              duration: motion(context, 320),
              curve: curve,
            ),
          );
        },
        Column(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            FittedBox(
              fit: BoxFit.scaleDown,
              child: text(
                voice.name_,
                36,
                weight: FontWeight.w700,
                tracking: -1,
                height: 1.1,
                lines: 1,
              ),
            ),
            if (voice.description case final about?) ...[
              gap(4),
              text(
                about,
                16,
                color: Tones.of(context).coverCaption,
                align: TextAlign.center,
                lines: 2,
              ),
            ],
          ],
        ),
        grow: false,
      ),
    );
  }

  Widget _agent(BuildContext context, VoiceAgentInfo each) {
    final tone = Tones.of(context);
    final chosen = each.id == agent?.id;
    final ready = each.problem == null;
    return Semantics(
      selected: chosen,
      child: Press(
        each.name_,
        () => _switch(each),
        ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 56),
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: 8),
            child: Row(
              children: [
                SizedBox(
                  width: 26,
                  child: DefaultTextStyle(
                    style: TextStyle(color: tone.ink),
                    child:
                        ProviderMark.of(
                          each.account ?? each.provider?.toLowerCase(),
                        )?.glyph(21, tinted: true) ??
                        WpGlyph(Icons.home_outlined, size: 21, color: tone.ink),
                  ),
                ),
                gap(14),
                Expanded(
                  child: Opacity(
                    opacity: ready ? 1 : .6,
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        text(
                          each.name_,
                          17,
                          tracking: -.2,
                          weight: chosen ? FontWeight.w600 : null,
                        ),
                        text(
                          ready || each.connectable
                              ? context.words.composerGoesTo(each.destination)
                              : each.reason ?? context.words.composerVoiceOff,
                          14.5,
                          color: tone.coverCaption,
                          height: 1.25,
                        ),
                      ],
                    ),
                  ),
                ),
                if (chosen)
                  WpGlyph(Icons.check, size: 19, color: tone.accent)
                else if (each.connectable)
                  text(
                    context.words.composerSignIn,
                    16,
                    weight: FontWeight.w500,
                    color: tone.accent,
                  ),
              ],
            ),
          ),
        ),
        grow: false,
        radius: 12,
      ),
    );
  }
}
