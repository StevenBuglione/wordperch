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
import '../voice/voice_choice.dart';
import 'agreement.dart';
import 'talk.dart';

typedef VoicesFeel = void Function(double level, {required bool waiting});

class LiveVoices extends StatefulWidget {
  const LiveVoices(
    this.talk, {
    required this.above,
    required this.feel,
    required this.start,
    required this.agree,
    super.key,
  });
  final ValueChanged<VoiceAgentInfo> agree;
  final LiveTalk talk;
  final double above;
  final VoicesFeel feel;
  final VoidCallback start;

  @override
  State<LiveVoices> createState() => LiveVoicesState();
}

class LiveVoicesState extends State<LiveVoices> {
  static const _settles = Duration(milliseconds: 380);
  static const _listens = Duration(milliseconds: 650);
  late final VoiceDesk desk = widget.talk.voices!;
  late final VoiceChoice choice = widget.talk.choice!;
  late VoiceAgentInfo? agent = desk.offer.current;
  late int page = _of(choice.inUse?.voice);
  late PageController pages = _controller();
  late final sampler = VoiceSampler(desk, widget.talk.sound!.samples);
  Timer? settling, listening, pulse;

  List<SpeechVoice> get voices => agent?.voices ?? const [];
  bool get asks => agent?.allowed == false;
  bool get hears => agent?.samples == true && !asks && voices.isNotEmpty;

  String? get _answers => desk.offer.agents
      .where((each) => each.id == agent?.id)
      .firstOrNull
      ?.answeredBy;

  int _of(String? id) =>
      math.max(0, voices.indexWhere((voice) => voice.id == id));

  PageController _controller() =>
      PageController(initialPage: page, viewportFraction: .43);

  @override
  void initState() {
    super.initState();
    sampler.addListener(_sampled);
    _try();
  }

  void _try() {
    final now = agent;
    widget.talk.trying = now == null || voices.isEmpty
        ? null
        : (now, voices[page].id);
  }

  @override
  void dispose() {
    widget.talk.trying = null;
    settling?.cancel();
    listening?.cancel();
    pulse?.cancel();
    sampler
      ..removeListener(_sampled)
      ..dispose();
    pages.dispose();
    super.dispose();
  }

  void _sampled() {
    pulse?.cancel();
    final waiting = sampler.loading != null;
    widget.feel(0, waiting: waiting);
    if (sampler.playing == null) return;
    pulse = Timer.periodic(
      const Duration(milliseconds: 33),
      (_) => widget.feel(math.max(sampler.level, .01), waiting: false),
    );
  }

  void _hear() {
    listening?.cancel();
    final now = agent;
    if (!mounted || now == null || !hears) return;
    unawaited(
      sampler.hear(
        now,
        voices[page].id,
        Localizations.localeOf(context).toLanguageTag(),
      ),
    );
  }

  Future<void> _begin() async {
    settling?.cancel();
    _want();
    final saved = await choice.save(agreed: true);
    if (mounted && saved) widget.start();
  }

  void _want() {
    final now = agent;
    if (now == null) return;
    choice.want(now, voices.isEmpty ? null : voices[page].id);
  }

  void _arrived(int next) {
    Haptics.selection();
    setState(() => page = next);
    _try();
    _want();
    settling?.cancel();
    listening?.cancel();
    sampler.stop();
    settling = Timer(_settles, () => unawaited(choice.save()));
    listening = Timer(_listens, _hear);
  }

  void _go(int to) {
    if (to == page) return sampler.active ? sampler.stop() : _hear();
    if (to < 0 || to >= voices.length) return;
    unawaited(
      pages.animateToPage(to, duration: motion(context, 320), curve: curve),
    );
  }

  void _switch(VoiceAgentInfo next) {
    if (next.turnOn != null || next.question == true) {
      sampler.stop();
      return widget.agree(next);
    }
    if (next.connectable) return unawaited(widget.talk.signIn());
    if (next.id == agent?.id || next.problem != null) return;
    Haptics.set();
    settling?.cancel();
    listening?.cancel();
    sampler.stop();
    final old = pages;
    setState(() {
      agent = next;
      page = _of(next.voice);
      pages = _controller();
    });
    _try();
    WidgetsBinding.instance.addPostFrameCallback((_) => old.dispose());
    _want();
    unawaited(choice.save());
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final scale = MediaQuery.textScalerOf(context).scale(1);
    final names = 46 + 62 * math.min(scale, 2.0);
    return Column(
      children: [
        SizedBox(
          height: widget.above + names,
          child: voices.isEmpty
              ? Padding(
                  padding: EdgeInsets.only(top: widget.above),
                  child: Center(
                    child: text(
                      agent?.name_ ?? '',
                      34,
                      weight: FontWeight.w700,
                      tracking: -.9,
                      lines: 1,
                      phone: PhoneText.page,
                    ),
                  ),
                )
              : _carousel(context),
        ),
        ListenableBuilder(
          listenable: Listenable.merge([sampler, choice]),
          builder: (context, _) => _Standing(
            icon: _standing(context).$1,
            words: _standing(context).$2,
            waits: sampler.loading != null || choice.saving,
          ),
        ),
        Expanded(
          child: Align(
            alignment: Alignment.bottomCenter,
            child: ListView(
              shrinkWrap: true,
              physics: const ClampingScrollPhysics(),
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
                if (asks || widget.talk.asking)
                  Padding(
                    padding: const EdgeInsets.only(top: 10, left: 40),
                    child: text(
                      switch (widget.talk.subject) {
                        final book? => context.words.talkTermsBook(book.title),
                        null => context.words.talkTerms,
                      },
                      14.5,
                      color: tone.coverCaption,
                      height: 1.3,
                      phone: PhoneText.second,
                    ),
                  ),
                if (_answers case final who?)
                  Padding(
                    padding: const EdgeInsets.only(top: 10, left: 40),
                    child: text(
                      context.words.talkAnsweredBy(who),
                      14.5,
                      color: tone.coverCaption,
                      height: 1.3,
                      phone: PhoneText.second,
                    ),
                  ),
                if (desk.offer.agents.length == 1)
                  Padding(
                    padding: const EdgeInsets.only(top: 10, left: 40),
                    child: text(
                      context.words.composerOneVoiceService,
                      14.5,
                      color: tone.coverCaption,
                      height: 1.3,
                      phone: PhoneText.second,
                    ),
                  ),
              ],
            ),
          ),
        ),
        if (asks || widget.talk.asking)
          Padding(
            padding: const EdgeInsets.fromLTRB(24, 14, 24, 4),
            child: LiveAction(
              context.words.composerStartTalking,
              () => unawaited(_begin()),
            ),
          ),
        gap(8),
      ],
    );
  }

  String _name(String? id) =>
      voices.where((voice) => voice.id == id).firstOrNull?.name_ ??
      agent?.name_ ??
      '';

  (IconData?, String) _standing(BuildContext context) {
    final w = context.words;
    if (asks) return (null, '');
    if (choice.failed) {
      final kept = desk.offer.current;
      final name =
          kept?.voices
              .where((voice) => voice.id == kept.voice)
              .firstOrNull
              ?.name_ ??
          kept?.name_ ??
          '';
      return (Icons.error_outline_rounded, w.voicePickKept(name));
    }
    if (choice.saving) return (null, w.voicePickSaving);
    if (sampler.loading != null) return (null, w.voicePickLoading);
    if (sampler.problem != null) return (null, w.listenVoicesFailed);
    final now = choice.inUse;
    final uses =
        now?.agent == agent?.id &&
        (voices.isEmpty || now?.voice == voices[page].id);
    return uses ? (Icons.check_rounded, w.voicePickInUse) : (null, '');
  }

  Widget _carousel(BuildContext context) => Semantics(
    container: true,
    label: context.words.talkVoice,
    value: _name(voices[page].id),
    increasedValue: page + 1 < voices.length ? voices[page + 1].name_ : null,
    decreasedValue: page > 0 ? voices[page - 1].name_ : null,
    onIncrease: page + 1 < voices.length ? () => _go(page + 1) : null,
    onDecrease: page > 0 ? () => _go(page - 1) : null,
    child: PageView.builder(
      key: ValueKey(agent?.id),
      controller: pages,
      onPageChanged: _arrived,
      itemCount: voices.length,
      itemBuilder: _voice,
    ),
  );

  Widget _voice(BuildContext context, int i) {
    final voice = voices[i];
    final label = [voice.name_, ?voice.description].join(', ');
    return Semantics(
      button: true,
      label: label,
      excludeSemantics: true,
      onTap: () => _go(i),
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: () => _go(i),
        child: Padding(
          padding: EdgeInsets.only(top: widget.above),
          child: AnimatedBuilder(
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
            child: Column(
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
                    phone: PhoneText.page,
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
                    phone: PhoneText.body,
                  ),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _agent(BuildContext context, VoiceAgentInfo each) {
    final tone = Tones.of(context);
    final w = context.words;
    final chosen = each.id == agent?.id;
    final ready = each.problem == null;
    final step = each.turnOn != null
        ? w.adminTurnOn
        : each.question == true
        ? w.talkAnswer
        : each.connectable
        ? w.composerSignIn
        : null;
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
                    opacity: ready || each.turnOn != null ? 1 : .6,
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
                          each.turnOn != null
                              ? w.talkTurnOnNote
                              : each.question == true
                              ? w.connectQuestionTitle(
                                  each.provider ?? each.name_,
                                )
                              : ready || each.connectable
                              ? w.composerGoesTo(each.destination)
                              : each.reason ?? w.composerVoiceOff,
                          14.5,
                          color: tone.coverCaption,
                          height: 1.25,
                          phone: PhoneText.second,
                        ),
                      ],
                    ),
                  ),
                ),
                if (chosen || step != null) gap(8),
                if (chosen)
                  WpGlyph(Icons.check, size: 19, color: tone.accent)
                else if (step != null)
                  text(
                    step,
                    16,
                    weight: FontWeight.w500,
                    color: tone.accent,
                    phone: PhoneText.body,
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

class _Standing extends StatelessWidget {
  const _Standing({
    required this.icon,
    required this.words,
    required this.waits,
  });
  final IconData? icon;
  final String words;
  final bool waits;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return ConstrainedBox(
      constraints: const BoxConstraints(minHeight: 40),
      child: Padding(
        padding: const EdgeInsets.fromLTRB(24, 8, 24, 0),
        child: AnimatedSwitcher(
          duration: motion(context, 180),
          child: Semantics(
            key: ValueKey(words),
            liveRegion: true,
            child: Row(
              mainAxisAlignment: MainAxisAlignment.center,
              spacing: 8,
              children: [
                if (waits)
                  SizedBox.square(
                    dimension: 14,
                    child: CircularProgressIndicator(
                      strokeWidth: 1.8,
                      color: tone.ink,
                    ),
                  )
                else if (icon case final icon?)
                  WpGlyph(icon, size: 17, color: tone.ink),
                Flexible(
                  child: text(
                    words,
                    15.5,
                    color: tone.ink,
                    height: 1.25,
                    phone: PhoneText.second,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
